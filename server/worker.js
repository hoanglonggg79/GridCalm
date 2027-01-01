// GridCalm — Cloudflare Worker (ES module). Binding D1: DB. See README for OAuth secrets.
const GOOGLE_CLIENT_ID = '97772537999-d2thoa0ks61pmnt0a483ivtu8ta45s5s.apps.googleusercontent.com';
const PROVIDERS = {
  google: { name: 'Google', authorize: 'https://accounts.google.com/o/oauth2/v2/auth', token: 'https://oauth2.googleapis.com/token', profile: 'https://openidconnect.googleapis.com/v1/userinfo', scope: 'openid profile' },
  discord: { name: 'Discord', authorize: 'https://discord.com/oauth2/authorize', token: 'https://discord.com/api/v10/oauth2/token', profile: 'https://discord.com/api/v10/users/@me', scope: 'identify' },
};
const callbackPath = provider => `/auth/callback/${provider}`;
const credentials = (env, provider) => provider === 'google'
  ? { id: env.GOOGLE_CLIENT_ID || GOOGLE_CLIENT_ID, secret: env.GOOGLE_CLIENT_SECRET }
  : { id: env.DISCORD_CLIENT_ID, secret: env.DISCORD_CLIENT_SECRET };
const enabled = (env, provider) => {
  const config = credentials(env, provider);
  return Boolean(config.id && config.secret);
};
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
  // Only static messages/provider names belong here; never interpolate profile or request data.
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

async function sessionKey(request) {
  const token = request.headers.get('Authorization')?.match(/^Bearer ([A-Za-z0-9_-]{43})$/i)?.[1];
  return token ? hash(token) : null;
}

async function start(request, env, origin) {
  const text = await request.text();
  let body = {};
  if (text) {
    if (!request.headers.get('Content-Type')?.startsWith('application/json')) return error('expected_json', 415);
    try { body = JSON.parse(text); } catch { return error('invalid_request', 400); }
    if (!body || typeof body !== 'object' || Array.isArray(body)) return error('invalid_request', 400);
  }
  const provider = body.provider ?? 'google';
  const intent = body.intent ?? 'login';
  if (typeof provider !== 'string' || !Object.hasOwn(PROVIDERS, provider) || !['login', 'link'].includes(intent)) return error('invalid_request', 400);
  if (!enabled(env, provider)) return error('provider_unavailable', 503);
  let key = null, userId = null;
  if (intent === 'link') {
    key = await sessionKey(request);
    const session = key && await env.DB.prepare('SELECT user_id FROM sessions WHERE token_hash=? AND expires_at>?').bind(key, now()).first();
    if (!session) return error('unauthorized', 401);
    userId = session.user_id; // Never accept a target user ID from the caller.
  }
  const id = random();
  const poll = random(); // Only the game holds this; never put it in a URL/cookie.
  const pairing = String(crypto.getRandomValues(new Uint32Array(1))[0] % 1000000).padStart(6, '0');
  await env.DB.prepare(`INSERT INTO login_requests(id,poll_hash,pairing_hash,status,expires_at,provider,intent,link_user_id,link_session_hash)
    VALUES(?,?,?,'new',?,?,?,?,?)`)
    .bind(id, await hash(poll), await hash(id + pairing), now() + LOGIN_TTL, provider, intent, userId, key).run();
  return json({ login_url: `${origin}/auth/${provider}?id=${id}`, pairing_code: pairing, poll_token: poll, expires_in: LOGIN_TTL, interval: 3, provider, intent }, 201);
}

function pairingPage(provider, intent, retry = false) {
  const name = PROVIDERS[provider].name;
  const linking = intent === 'link';
  return new Response(`<!doctype html><html lang="vi"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
    <title>GridCalm</title><h1>${linking ? 'Liên kết tài khoản' : 'Đăng nhập'} GridCalm</h1>
    <p>Chỉ nhập mã hiển thị trong game trên máy của bạn. Không dùng mã người khác gửi.</p>
    ${linking ? `<p>Bạn sắp thêm ${name} làm cách đăng nhập cho tài khoản GridCalm đang mở trong game. Chỉ tiếp tục với tài khoản ${name} của chính bạn.</p>` : ''}
    ${retry ? '<p>Mã không đúng. Hãy kiểm tra lại.</p>' : ''}
    <form method="post"><label>Mã ghép nối <input name="code" inputmode="numeric" pattern="[0-9]{6}" maxlength="6" required autofocus></label>
    <button>${linking ? 'Liên kết' : 'Tiếp tục với'} ${name}</button></form></html>`, { headers: {
      ...headers, 'Content-Type': 'text/html; charset=utf-8',
      // no-referrer makes the browser send Origin: null on form POST.
      'Referrer-Policy': 'strict-origin',
    } });
}

async function authorize(request, env, url, provider) {
  const db = env.DB;
  const id = url.searchParams.get('id');
  if (!valid(id)) return page('Hãy bắt đầu đăng nhập từ GridCalm.');
  const login = await db.prepare("SELECT intent FROM login_requests WHERE id=? AND provider=? AND status='new' AND expires_at>?")
    .bind(id, provider, now()).first();
  if (!login) return page('Liên kết đã dùng hoặc hết hạn. Hãy bắt đầu lại từ game.');
  if (request.method === 'GET') return pairingPage(provider, login.intent);
  if (request.headers.get('Origin') !== url.origin) return error('invalid_origin', 403);
  const pairing = (await request.formData().catch(() => null))?.get('code');
  if (typeof pairing !== 'string' || !/^\d{6}$/.test(pairing)) return pairingPage(provider, login.intent, true);
  const pairingHash = await hash(id + pairing);
  const attempt = await db.prepare(`UPDATE login_requests SET attempts=attempts+1,
    status=CASE WHEN pairing_hash<>? AND attempts>=4 THEN 'failed' ELSE status END
    WHERE id=? AND provider=? AND status='new' AND expires_at>? RETURNING pairing_hash,status`)
    .bind(pairingHash, id, provider, now()).first();
  if (!attempt || attempt.status === 'failed') return page('Hãy bắt đầu lại từ game.');
  if (attempt.pairing_hash !== pairingHash) return pairingPage(provider, login.intent, true);
  const state = random(), browser = random(), verifier = random();
  const result = await db.prepare(`UPDATE login_requests SET status='open',state_hash=?,browser_hash=?,verifier=?
    WHERE id=? AND provider=? AND status='new' AND expires_at>?`)
    .bind(await hash(state), await hash(browser), verifier, id, provider, now()).run();
  if (!result.meta.changes) return page('Liên kết đã dùng hoặc hết hạn. Hãy bắt đầu lại từ game.');
  const config = credentials(env, provider);
  const params = new URLSearchParams({
    client_id: config.id, redirect_uri: url.origin + callbackPath(provider), response_type: 'code',
    scope: PROVIDERS[provider].scope, prompt: provider === 'google' ? 'select_account' : 'consent', state,
  });
  // Google's web flow supports PKCE; Discord uses the confidential web client secret.
  if (provider === 'google') {
    params.set('code_challenge', await hash(verifier));
    params.set('code_challenge_method', 'S256');
  }
  return new Response(null, { status: 303, headers: {
    ...headers, Location: `${PROVIDERS[provider].authorize}?${params}`,
    'Set-Cookie': cookie(browser, LOGIN_TTL),
  } });
}

async function providerProfile(env, origin, provider, code, verifier) {
  const config = credentials(env, provider);
  const body = new URLSearchParams({
    client_id: config.id, client_secret: config.secret, code,
    redirect_uri: origin + callbackPath(provider), grant_type: 'authorization_code',
  });
  if (provider === 'google') body.set('code_verifier', verifier);
  const token = await fetch(PROVIDERS[provider].token, {
    method: 'POST', redirect: 'error', signal: AbortSignal.timeout(10000), body,
  });
  if (!token.ok) throw new Error('provider_token');
  const { access_token } = await token.json();
  if (typeof access_token !== 'string' || !access_token) throw new Error('provider_token');
  const info = await fetch(PROVIDERS[provider].profile, {
    headers: { Authorization: `Bearer ${access_token}` }, redirect: 'error', signal: AbortSignal.timeout(10000),
  });
  if (!info.ok) throw new Error('provider_profile');
  const profile = await info.json();
  const subject = provider === 'google' ? profile.sub : profile.id;
  if (typeof subject !== 'string' || !subject || (provider === 'discord' && !/^\d{1,20}$/.test(subject))) throw new Error('provider_profile');
  const rawName = provider === 'google' ? profile.name : profile.global_name || profile.username;
  const name = typeof rawName === 'string' && rawName.trim() ? rawName.trim().slice(0, 80) : 'Người chơi';
  const avatar = provider === 'google'
    ? (typeof profile.picture === 'string' && profile.picture.startsWith('https://') ? profile.picture : null)
    : (typeof profile.avatar === 'string' && /^(a_)?[a-f0-9]{32}$/.test(profile.avatar)
      ? `https://cdn.discordapp.com/avatars/${subject}/${profile.avatar}.png` : null);
  return { subject, name, avatar };
}

async function callback(request, env, url, provider) {
  const db = env.DB;
  const state = url.searchParams.get('state');
  const browser = (request.headers.get('Cookie') || '').split(';').map(s => s.trim())
    .find(s => s.startsWith(COOKIE + '='))?.slice(COOKIE.length + 1);
  if (!valid(state) || !valid(browser)) return page('Phiên không hợp lệ. Hãy mở lại từ game.');
  const login = await db.prepare(`UPDATE login_requests SET status='processing'
    WHERE state_hash=? AND browser_hash=? AND provider=? AND status='open' AND expires_at>?
    RETURNING id,verifier,expires_at,intent,link_session_hash,link_user_id`)
    .bind(await hash(state), await hash(browser), provider, now()).first();
  if (!login) return page('Phiên đã dùng hoặc hết hạn. Hãy mở lại từ game.');
  const code = url.searchParams.get('code');
  try {
    if (!code || url.searchParams.has('error')) throw new Error('cancelled');
    const profile = await providerProfile(env, url.origin, provider, code, login.verifier);
    const time = now();
    if (login.expires_at <= time) return page('Phiên đã hết hạn. Hãy bắt đầu lại từ game.');
    if (login.intent === 'link') {
      const result = await db.prepare(`UPDATE login_requests SET status='ready',link_subject=?,verifier=NULL
        WHERE id=? AND status='processing' AND expires_at>? AND EXISTS(
          SELECT 1 FROM sessions WHERE token_hash=link_session_hash AND user_id=link_user_id AND expires_at>?)`)
        .bind(profile.subject, login.id, time, time).run();
      if (!result.meta.changes) throw new Error('link_session_expired');
      // No identity changes here: the original authenticated game must finish the link by polling.
      return page(`Đã xác minh ${PROVIDERS[provider].name}. Quay lại GridCalm để hoàn tất liên kết; game sẽ báo nếu tài khoản đã được liên kết nơi khác.`, 200);
    }
    const lookup = 'SELECT user_id FROM identities WHERE provider=? AND provider_user_id=?';
    const active = "SELECT 1 FROM login_requests WHERE id=? AND status='processing' AND expires_at>?";
    const newId = crypto.randomUUID();
    // One D1 transaction: existing identities keep their user ID, including linked identities.
    const results = await db.batch([
      db.prepare(`INSERT INTO users(id,display_name,avatar_url,created_at,last_login_at)
        SELECT COALESCE((${lookup}),?),?,?,?,? WHERE EXISTS(${active})
        ON CONFLICT(id) DO UPDATE SET last_login_at=excluded.last_login_at,
        display_name=excluded.display_name,avatar_url=excluded.avatar_url`)
        .bind(provider, profile.subject, newId, profile.name, profile.avatar, time, time, login.id, time),
      db.prepare(`INSERT INTO identities(provider,provider_user_id,user_id)
        SELECT ?,?,? WHERE EXISTS(${active}) ON CONFLICT(provider,provider_user_id) DO NOTHING`)
        .bind(provider, profile.subject, newId, login.id, time),
      db.prepare(`UPDATE login_requests SET status='ready',user_id=(${lookup}),verifier=NULL
        WHERE id=? AND status='processing' AND expires_at>?`).bind(provider, profile.subject, login.id, time),
    ]);
    if (!results[2].meta.changes) return page('Phiên đã hết hạn hoặc bị huỷ. Hãy bắt đầu lại từ game.');
    return page(`Đăng nhập ${PROVIDERS[provider].name} thành công. Bạn có thể đóng tab này và quay lại GridCalm.`, 200);
  } catch (err) {
    const failure = err.message === 'link_session_expired' ? 'link_session_expired' : 'login_failed';
    await db.prepare(`UPDATE login_requests SET status='failed',failure_code=?,verifier=NULL WHERE id=? AND status='processing'`)
      .bind(failure, login.id).run();
    if (code && err.message !== 'link_session_expired') console.error(['provider_token','provider_profile'].includes(err.message) ? `${provider}_${err.message}` : 'callback_failed');
    return page(code ? 'Không thể hoàn tất. Hãy thử lại từ game.' : 'Đã huỷ đăng nhập hoặc liên kết.');
  }
}

async function poll(request, db, cancel = false) {
  if (!request.headers.get('Content-Type')?.startsWith('application/json')) return error('expected_json', 415);
  const body = await request.json().catch(() => null);
  if (!valid(body?.poll_token)) return error('invalid_poll_token', 400);
  const key = await hash(body.poll_token);
  const login = await db.prepare('SELECT status,intent,link_session_hash,link_user_id,failure_code FROM login_requests WHERE poll_hash=? AND expires_at>?')
    .bind(key, now()).first();
  if (!login) return error('expired_or_used', 410);
  if (login.intent === 'link') {
    const session = await sessionKey(request);
    if (!session || session !== login.link_session_hash) return error('unauthorized', 401);
    const active = await db.prepare('SELECT user_id FROM sessions WHERE token_hash=? AND user_id=? AND expires_at>?')
      .bind(session, login.link_user_id, now()).first();
    if (!active) return error('unauthorized', 401);
  }
  if (cancel) {
    const result = await db.prepare('DELETE FROM login_requests WHERE poll_hash=?').bind(key).run();
    return result.meta.changes ? json({ status: 'cancelled' }) : error('expired_or_used', 410);
  }
  if (login.status === 'failed') return error(login.failure_code || 'login_failed', 403);
  if (login.status !== 'ready') return json({ status: 'pending' }, 202);
  const time = now();
  if (login.intent === 'link') {
    const active = `SELECT l.* FROM login_requests l JOIN sessions s
      ON s.token_hash=l.link_session_hash AND s.user_id=l.link_user_id
      WHERE l.poll_hash=? AND l.status='ready' AND l.intent='link' AND l.expires_at>? AND s.expires_at>?`;
    // Atomic attach + result + consume. Neither provider conflicts nor concurrent polls can move an identity.
    const results = await db.batch([
      db.prepare(`INSERT INTO identities(provider,provider_user_id,user_id)
        SELECT provider,link_subject,link_user_id FROM (${active}) WHERE link_subject IS NOT NULL
        ON CONFLICT DO NOTHING`).bind(key, time, time),
      db.prepare(`SELECT l.link_user_id,l.provider,i.user_id AS owner FROM (${active}) l
        LEFT JOIN identities i ON i.provider=l.provider AND i.provider_user_id=l.link_subject`).bind(key, time, time),
      db.prepare(`DELETE FROM login_requests WHERE id IN (SELECT id FROM (${active}))`).bind(key, time, time),
    ]);
    const result = results[1].results[0];
    if (!result) return error('expired_or_used', 410);
    return result.owner === result.link_user_id
      ? json({ status: 'linked', provider: result.provider }) : error('identity_conflict', 409);
  }
  const token = random();
  const [created] = await db.batch([
    db.prepare(`INSERT INTO sessions(token_hash,user_id,expires_at)
      SELECT ?,user_id,? FROM login_requests WHERE poll_hash=? AND intent='login' AND status='ready' AND expires_at>?`)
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
  if (!db) return error('missing_configuration', 503);
  const authRoute = url.pathname.match(/^\/auth\/(callback\/)?(google|discord)$/);
  if (authRoute && (request.method === 'GET' || (!authRoute[1] && request.method === 'POST'))) {
    const provider = authRoute[2];
    if (!enabled(env, provider)) return error('provider_unavailable', 503);
    return authRoute[1] ? callback(request, env, url, provider) : authorize(request, env, url, provider);
  }
  switch (endpoint) {
    case 'GET /health': {
      // Reading the new columns also detects a missing migration.
      await db.prepare('SELECT provider,intent,link_user_id,link_session_hash,link_subject,failure_code FROM login_requests LIMIT 1').first();
      const providers = Object.fromEntries(Object.keys(PROVIDERS).map(provider => [provider, {
        enabled: enabled(env, provider), redirect_uri: url.origin + callbackPath(provider),
      }]));
      return json({ ok: true, redirect_uri: providers.google.redirect_uri, providers });
    }
    case 'POST /auth/start':
      ctx.waitUntil(cleanup(db));
      return start(request, env, url.origin);
    case 'POST /auth/poll': return poll(request, db);
    case 'POST /auth/cancel': return poll(request, db, true);
    case 'GET /me':
    case 'POST /auth/logout': {
      const key = await sessionKey(request);
      if (!key) return error('unauthorized', 401);
      if (endpoint === 'POST /auth/logout') {
        await db.prepare('DELETE FROM sessions WHERE token_hash=?').bind(key).run();
        return json({ ok: true });
      }
      const user = await db.prepare(`SELECT u.id,u.display_name,u.avatar_url,u.created_at FROM users u
        JOIN sessions s ON s.user_id=u.id WHERE s.token_hash=? AND s.expires_at>?`).bind(key, now()).first();
      if (!user) return error('unauthorized', 401);
      const identities = await db.prepare('SELECT provider FROM identities WHERE user_id=? ORDER BY provider').bind(user.id).all();
      return json({ user: { ...user, providers: identities.results.map(identity => identity.provider) } });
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
