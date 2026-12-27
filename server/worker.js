// GridCalm — Cloudflare Worker (ES module). Binding D1: DB. Secret: GOOGLE_CLIENT_SECRET.
const CLIENT_ID = '97772537999-d2thoa0ks61pmnt0a483ivtu8ta45s5s.apps.googleusercontent.com';
const CALLBACK = '/auth/callback/google';
const LOGIN_TTL = 300;
const SESSION_TTL = 30 * 86400;
const COOKIE = '__Host-gridcalm';
const now = () => Math.floor(Date.now() / 1000);
const encode = bytes => btoa(String.fromCharCode(...bytes)).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '');
const random = () => encode(crypto.getRandomValues(new Uint8Array(32)));
const hash = async text => encode(new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text))));
const valid = value => typeof value === 'string' && /^[A-Za-z0-9_-]{43}$/.test(value);
const headers = {
  'Cache-Control': 'no-store',
  'Referrer-Policy': 'no-referrer',
  'X-Content-Type-Options': 'nosniff',
  'Content-Security-Policy': "default-src 'none'; frame-ancestors 'none'; base-uri 'none'",
};
const json = (data, status = 200) => Response.json(data, { status, headers });
const error = (name, status) => json({ error: name }, status);
const cookie = (value, ttl) => `${COOKIE}=${value}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age=${ttl}`;

function page(message, status = 400) {
  return new Response(`<!doctype html><html lang="vi"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>GridCalm</title><h1>GridCalm</h1><p>${message}</p></html>`, {
    status, headers: { ...headers, 'Content-Type': 'text/html; charset=utf-8', 'Set-Cookie': cookie('', 0) },
  });
}

async function cleanup(db) {
  const time = now();
  await db.batch([
    db.prepare('DELETE FROM login_requests WHERE expires_at <= ?').bind(time),
    db.prepare('DELETE FROM sessions WHERE expires_at <= ?').bind(time),
  ]);
}

async function start(db, origin) {
  const id = random();
  const poll = random(); // Chỉ game giữ mã này, không đưa vào URL hay cookie.
  const pairing = String(crypto.getRandomValues(new Uint32Array(1))[0] % 1000000).padStart(6, '0');
  await db.prepare(`INSERT INTO login_requests(id,poll_hash,pairing_hash,status,expires_at) VALUES(?,?,?,'new',?)`)
    .bind(id, await hash(poll), await hash(id + pairing), now() + LOGIN_TTL).run();
  return json({ login_url: `${origin}/auth/google?id=${id}`, pairing_code: pairing, poll_token: poll, expires_in: LOGIN_TTL, interval: 3 }, 201);
}

function pairingPage(retry = false) {
  return new Response(`<!doctype html><html lang="vi"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
    <title>GridCalm</title><h1>Đăng nhập GridCalm</h1><p>Chỉ nhập mã hiển thị trong game trên máy của bạn. Không dùng mã người khác gửi.</p>
    ${retry ? '<p>Mã không đúng. Hãy kiểm tra lại.</p>' : ''}
    <form method="post"><label>Mã ghép nối <input name="code" inputmode="numeric" pattern="[0-9]{6}" maxlength="6" required autofocus></label>
    <button>Tiếp tục với Google</button></form></html>`, { headers: {
      ...headers, 'Content-Type': 'text/html; charset=utf-8',
      // no-referrer khiến trình duyệt gửi Origin: null khi POST form.
      'Referrer-Policy': 'strict-origin',
    } });
}

async function authorize(request, db, url) {
  const id = url.searchParams.get('id');
  if (!valid(id)) return page('Hãy bắt đầu đăng nhập từ GridCalm.');
  if (request.method === 'GET') return pairingPage();
  if (request.headers.get('Origin') !== url.origin) return error('invalid_origin', 403);
  const pairing = (await request.formData().catch(() => null))?.get('code');
  if (typeof pairing !== 'string' || !/^\d{6}$/.test(pairing)) return pairingPage(true);
  const pairingHash = await hash(id + pairing);
  const attempt = await db.prepare(`UPDATE login_requests SET attempts=attempts+1,
    status=CASE WHEN pairing_hash<>? AND attempts>=4 THEN 'failed' ELSE status END
    WHERE id=? AND status='new' AND expires_at>? RETURNING pairing_hash,status`)
    .bind(pairingHash, id, now()).first();
  if (!attempt || attempt.status === 'failed') return page('Hãy bắt đầu lại từ game.');
  if (attempt.pairing_hash !== pairingHash) return pairingPage(true);
  const state = random(), browser = random(), verifier = random();
  const result = await db.prepare(`UPDATE login_requests SET status='open',state_hash=?,browser_hash=?,verifier=?
    WHERE id=? AND status='new' AND expires_at>?`)
    .bind(await hash(state), await hash(browser), verifier, id, now()).run();
  if (!result.meta.changes) return page('Liên kết đã dùng hoặc hết hạn. Hãy đăng nhập lại từ game.');
  const params = new URLSearchParams({
    client_id: CLIENT_ID, redirect_uri: url.origin + CALLBACK, response_type: 'code',
    scope: 'openid profile', prompt: 'select_account', state,
    code_challenge: await hash(verifier), code_challenge_method: 'S256',
  });
  return new Response(null, { status: 303, headers: {
    ...headers, Location: `https://accounts.google.com/o/oauth2/v2/auth?${params}`,
    'Set-Cookie': cookie(browser, LOGIN_TTL),
  } });
}

async function googleProfile(env, origin, code, verifier) {
  const token = await fetch('https://oauth2.googleapis.com/token', {
    method: 'POST', redirect: 'error', signal: AbortSignal.timeout(10000),
    body: new URLSearchParams({
      client_id: CLIENT_ID, client_secret: env.GOOGLE_CLIENT_SECRET, code,
      code_verifier: verifier, redirect_uri: origin + CALLBACK, grant_type: 'authorization_code',
    }),
  });
  if (!token.ok) throw new Error('google_token');
  const { access_token } = await token.json();
  if (!access_token) throw new Error('google_token');
  // Lấy sub trực tiếp từ Google bằng token vừa đổi, không nhận hồ sơ từ client.
  const info = await fetch('https://openidconnect.googleapis.com/v1/userinfo', {
    headers: { Authorization: `Bearer ${access_token}` }, redirect: 'error', signal: AbortSignal.timeout(10000),
  });
  if (!info.ok) throw new Error('google_profile');
  const profile = await info.json();
  if (typeof profile.sub !== 'string' || !profile.sub) throw new Error('google_profile');
  return profile;
}

async function callback(request, env, url) {
  const db = env.DB;
  const state = url.searchParams.get('state');
  const browser = (request.headers.get('Cookie') || '').split(';').map(s => s.trim())
    .find(s => s.startsWith(COOKIE + '='))?.slice(COOKIE.length + 1);
  if (!valid(state) || !valid(browser)) return page('Phiên không hợp lệ. Hãy mở lại từ game.');
  const login = await db.prepare(`UPDATE login_requests SET status='processing'
    WHERE state_hash=? AND browser_hash=? AND status='open' AND expires_at>? RETURNING id,verifier,expires_at`)
    .bind(await hash(state), await hash(browser), now()).first();
  if (!login) return page('Phiên đã dùng hoặc hết hạn. Hãy mở lại từ game.');
  const code = url.searchParams.get('code');
  try {
    if (!code || url.searchParams.has('error')) throw new Error('cancelled');
    const profile = await googleProfile(env, url.origin, code, login.verifier);
    const name = profile.name?.trim().slice(0, 80) || 'Người chơi';
    const avatar = profile.picture?.startsWith('https://') ? profile.picture : null;
    const time = now();
    if (login.expires_at <= time) return page('Phiên đã hết hạn. Hãy đăng nhập lại.');
    const lookup = `SELECT user_id FROM identities WHERE provider='google' AND provider_user_id=?`;
    const newId = crypto.randomUUID();
    // D1 batch chạy trong một transaction, kể cả khi cùng tài khoản đăng nhập từ hai máy.
    const results = await db.batch([
      db.prepare(`INSERT INTO users(id,display_name,avatar_url,created_at,last_login_at)
        VALUES(COALESCE((${lookup}),?),?,?,?,?) ON CONFLICT(id) DO UPDATE SET
        last_login_at=excluded.last_login_at, display_name=excluded.display_name, avatar_url=excluded.avatar_url`)
        .bind(profile.sub, newId, name, avatar, time, time),
      db.prepare(`INSERT INTO identities(provider,provider_user_id,user_id) VALUES('google',?,?)
        ON CONFLICT(provider,provider_user_id) DO NOTHING`).bind(profile.sub, newId),
      db.prepare(`UPDATE login_requests SET status='ready',user_id=(${lookup}),verifier=NULL
        WHERE id=? AND status='processing' AND expires_at>?`).bind(profile.sub, login.id, time),
    ]);
    if (!results[2].meta.changes) return page('Phiên đã hết hạn. Hãy đăng nhập lại.');
    return page('Đăng nhập Google thành công. Bạn có thể đóng tab này và quay lại GridCalm.', 200);
  } catch (err) {
    await db.prepare(`UPDATE login_requests SET status='failed',verifier=NULL WHERE id=?`).bind(login.id).run();
    if (code) console.error(['google_token','google_profile'].includes(err.message) ? err.message : 'callback_failed');
    return page(code ? 'Đăng nhập thất bại. Hãy thử lại từ game.' : 'Đã huỷ đăng nhập.');
  }
}

async function poll(request, db) {
  if (!request.headers.get('Content-Type')?.startsWith('application/json')) return error('expected_json', 415);
  const body = await request.json().catch(() => null);
  if (!valid(body?.poll_token)) return error('invalid_poll_token', 400);
  const key = await hash(body.poll_token);
  const login = await db.prepare('SELECT status FROM login_requests WHERE poll_hash=? AND expires_at>?').bind(key, now()).first();
  if (!login) return error('expired_or_used', 410);
  if (login.status === 'failed') return error('login_failed', 403);
  if (login.status !== 'ready') return json({ status: 'pending' }, 202);
  const token = random();
  const time = now();
  // Chỉ một lần poll được phép đổi yêu cầu đăng nhập thành phiên.
  const [created] = await db.batch([
    db.prepare(`INSERT INTO sessions(token_hash,user_id,expires_at)
      SELECT ?,user_id,? FROM login_requests WHERE poll_hash=? AND status='ready' AND expires_at>?`)
      .bind(await hash(token), time + SESSION_TTL, key, time),
    db.prepare('DELETE FROM login_requests WHERE poll_hash=?').bind(key),
  ]);
  if (!created.meta.changes) return error('expired_or_used', 410);
  return json({ status: 'authenticated', token_type: 'Bearer', access_token: token, expires_in: SESSION_TTL });
}

async function route(request, env, ctx) {
  const url = new URL(request.url);
  const endpoint = `${request.method} ${url.pathname}`;
  const db = env.DB;
  if (!db || !env.GOOGLE_CLIENT_SECRET) return error('missing_configuration', 503);
  switch (endpoint) {
    case 'GET /health':
      await db.prepare('SELECT id FROM login_requests LIMIT 1').first();
      return json({ ok: true, redirect_uri: url.origin + CALLBACK });
    case 'POST /auth/start':
      ctx.waitUntil(cleanup(db));
      return start(db, url.origin);
    case 'GET /auth/google':
    case 'POST /auth/google': return authorize(request, db, url);
    case `GET ${CALLBACK}`: return callback(request, env, url);
    case 'POST /auth/poll': return poll(request, db);
    case 'GET /me':
    case 'POST /auth/logout': {
      const token = request.headers.get('Authorization')?.match(/^Bearer ([A-Za-z0-9_-]{43})$/i)?.[1];
      if (!token) return error('unauthorized', 401);
      const key = await hash(token);
      if (endpoint === 'POST /auth/logout') {
        await db.prepare('DELETE FROM sessions WHERE token_hash=?').bind(key).run();
        return json({ ok: true });
      }
      const user = await db.prepare(`SELECT u.id,u.display_name,u.avatar_url,u.created_at FROM users u
        JOIN sessions s ON s.user_id=u.id WHERE s.token_hash=? AND s.expires_at>?`).bind(key, now()).first();
      return user ? json({ user }) : error('unauthorized', 401);
    }
    default: return error('not_found', 404);
  }
}

export default {
  async fetch(request, env, ctx) {
    try {
      return await route(request, env, ctx);
    } catch {
      console.error('gridcalm_request_failed');
      return error('server_error', 500);
    }
  },
};
