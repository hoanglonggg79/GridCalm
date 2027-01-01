import test from 'node:test';
import assert from 'node:assert/strict';
import { DatabaseSync } from 'node:sqlite';
import { readFileSync } from 'node:fs';
import worker from './worker.js';

// SQL thật trong SQLite bộ nhớ; mô phỏng D1 và HTTP đến nhà cung cấp OAuth.
function database(schema = readFileSync(new URL('./schema.sql', import.meta.url), 'utf8')) {
  const sql = new DatabaseSync(':memory:');
  sql.exec(schema);
  return {
    exec(query) { sql.exec(query); },
    prepare(query) {
      const stmt = sql.prepare(query);
      return {
        args: [],
        bind(...args) { this.args = args; return this; },
        first() { return stmt.get(...this.args); },
        all() { return { results: stmt.all(...this.args) }; },
        run() {
          return stmt.columns().length ? { results: stmt.all(...this.args), meta: { changes: 0 } } : { meta: stmt.run(...this.args) };
        },
      };
    },
    batch(statements) {
      sql.exec('BEGIN');
      try {
        const results = statements.map(stmt => stmt.run());
        sql.exec('COMMIT');
        return results;
      } catch (err) { sql.exec('ROLLBACK'); throw err; }
    },
  };
}

const origin = 'https://gridcalm.example';
const env = { DB: database(), GOOGLE_CLIENT_SECRET: 'test-only' };
const call = (path, options) => worker.fetch(new Request(new URL(path, origin), options), env, { waitUntil() {} });
const start = async () => (await call('/auth/start', { method: 'POST' })).json();
const poll = login => call('/auth/poll', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ poll_token: login.poll_token }) });
const pair = login => call(login.login_url, { method: 'POST', headers: { Origin: origin }, body: new URLSearchParams({ code: login.pairing_code }) });

test('Form giữ Origin khi gửi mã lần đầu và khi nhập lại', async () => {
  const login = await start();
  const form = await call(login.login_url);
  assert.equal(form.headers.get('Referrer-Policy'), 'strict-origin');
  const retry = await pair({ ...login, pairing_code: login.pairing_code === '000000' ? '111111' : '000000' });
  assert.equal(retry.headers.get('Referrer-Policy'), 'strict-origin');
  const redirect = await pair(login);
  assert.equal(redirect.status, 303);
  assert.equal(redirect.headers.get('Referrer-Policy'), 'no-referrer');
});

test('Google → D1: PKCE, cookie, nhận phiên một lần, cùng user khi đăng nhập lại, logout', async t => {
  let challenge, name;
  t.mock.method(globalThis, 'fetch', async (url, options) => {
    if (url === 'https://oauth2.googleapis.com/token') {
      const verifier = options.body.get('code_verifier');
      assert.equal(Buffer.from(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(verifier))).toString('base64url'), challenge);
      return Response.json({ access_token: 'google-test' });
    }
    assert.equal(url, 'https://openidconnect.googleapis.com/v1/userinfo');
    assert.equal(options.headers.Authorization, 'Bearer google-test');
    return Response.json({ sub: '123', name });
  });
  let userId;
  for (let i = 0; i < 2; i++) {
    name = i === 0 ? 'Long' : 'Hoàng Long';
    const login = await start();
    assert.equal((await poll(login)).status, 202);
    const redirect = await pair(login);
    assert.equal(redirect.status, 303);
    const google = new URL(redirect.headers.get('Location'));
    challenge = google.searchParams.get('code_challenge');
    const callback = google.searchParams.get('redirect_uri') + '?code=test&state=' + google.searchParams.get('state');
    const headers = { Cookie: redirect.headers.get('Set-Cookie').split(';')[0] };
    assert.equal((await call(callback)).status, 400);
    assert.equal((await call(callback, { headers })).status, 200);
    assert.equal((await call(callback, { headers })).status, 400);
    const results = await Promise.all([poll(login), poll(login)]);
    assert.deepEqual(results.map(r => r.status).sort(), [200, 410]);
    const session = await results.find(r => r.ok).json();
    const auth = { Authorization: 'Bearer ' + session.access_token };
    const { user } = await (await call('/me', { headers: auth })).json();
    assert.equal(user.display_name, name);
    userId ??= user.id;
    assert.equal(user.id, userId);
    assert.equal((await call('/auth/logout', { method: 'POST', headers: auth })).status, 200);
    assert.equal((await call('/me', { headers: auth })).status, 401);
  }
});

test('Hết hạn trong lúc chờ Google không tạo tài khoản', async t => {
  const login = await start();
  const redirect = await pair(login);
  const google = new URL(redirect.headers.get('Location'));
  const callback = google.searchParams.get('redirect_uri') + '?code=test&state=' + google.searchParams.get('state');
  const headers = { Cookie: redirect.headers.get('Set-Cookie').split(';')[0] };
  const later = Date.now() + 301000;
  t.mock.method(globalThis, 'fetch', async url => {
    if (url === 'https://oauth2.googleapis.com/token') return Response.json({ access_token: 'test' });
    t.mock.method(Date, 'now', () => later);
    return Response.json({ sub: 'expired', name: 'Expired' });
  });
  assert.equal((await call(callback, { headers })).status, 400);
  assert.equal((await poll(login)).status, 410);
  assert.equal(env.DB.prepare("SELECT id FROM users WHERE display_name='Expired'").first(), undefined);
});

test('Huỷ ở Google báo thất bại cho game thay vì tiếp tục chờ', async () => {
  const login = await start();
  const redirect = await pair(login);
  const google = new URL(redirect.headers.get('Location'));
  const callback = google.searchParams.get('redirect_uri') + '?error=access_denied&state=' + google.searchParams.get('state');
  const headers = { Cookie: redirect.headers.get('Set-Cookie').split(';')[0] };
  assert.equal((await call(callback, { headers })).status, 400);
  assert.equal((await poll(login)).status, 403);
});

test('Khoá mã sau 5 lần sai và từ chối phiên hết hạn', async () => {
  const login = await start();
  const wrong = login.pairing_code === '000000' ? '111111' : '000000';
  for (let i = 0; i < 5; i++) await pair({ ...login, pairing_code: wrong });
  assert.equal((await pair(login)).status, 400);
  assert.equal((await poll(login)).status, 403);
  const expired = await start();
  env.DB.prepare('UPDATE login_requests SET expires_at=0').run();
  assert.equal((await poll(expired)).status, 410);
});

function fixture(overrides = {}) {
  const environment = { DB: database(), GOOGLE_CLIENT_SECRET: 'google-secret', DISCORD_CLIENT_ID: 'discord-client', DISCORD_CLIENT_SECRET: 'discord-secret', ...overrides };
  const request = (path, options) => worker.fetch(new Request(new URL(path, origin), options), environment, { waitUntil() {} });
  const post = (path, body, token) => request(path, {
    method: 'POST', headers: { 'Content-Type': 'application/json', ...(token ? { Authorization: `Bearer ${token}` } : {}) }, body: JSON.stringify(body),
  });
  const begin = async (provider = 'google', intent = 'login', token) => {
    const response = await post('/auth/start', { provider, intent }, token);
    assert.equal(response.status, 201);
    return response.json();
  };
  const authorize = async login => {
    const response = await request(login.login_url, { method: 'POST', headers: { Origin: origin }, body: new URLSearchParams({ code: login.pairing_code }) });
    assert.equal(response.status, 303);
    const url = new URL(response.headers.get('Location'));
    return {
      url, callback: url.searchParams.get('redirect_uri') + '?code=test&state=' + url.searchParams.get('state'),
      headers: { Cookie: response.headers.get('Set-Cookie').split(';')[0] },
    };
  };
  const complete = async login => {
    const flow = await authorize(login);
    assert.equal((await request(flow.callback, { headers: flow.headers })).status, 200);
    return flow;
  };
  const check = (login, token) => post('/auth/poll', { poll_token: login.poll_token }, token);
  const me = async token => {
    const response = await request('/me', { headers: { Authorization: `Bearer ${token}` } });
    assert.equal(response.status, 200);
    return (await response.json()).user;
  };
  const signIn = async (provider = 'google') => {
    const login = await begin(provider);
    await complete(login);
    const response = await check(login);
    assert.equal(response.status, 200);
    const session = await response.json();
    return { token: session.access_token, user: await me(session.access_token) };
  };
  return { env: environment, request, post, begin, authorize, complete, check, me, signIn };
}

function mockProviders(t, hook = () => {}) {
  const profiles = {
    google: { sub: 'google-1', name: 'Google Long' },
    discord: { id: '123456789012345678', global_name: 'Discord Long', username: 'long', avatar: 'a_' + 'a'.repeat(32) },
  };
  t.mock.method(globalThis, 'fetch', async (url, options) => {
    const provider = url.includes('discord.com') ? 'discord' : 'google';
    const isToken = url.endsWith('/token');
    if (isToken) {
      assert.equal(options.method, 'POST');
      assert.equal(options.body.get('client_secret'), provider + '-secret');
      assert.equal(options.body.get('redirect_uri'), origin + '/auth/callback/' + provider);
      if (provider === 'discord') {
        assert.equal(options.body.get('client_id'), 'discord-client');
        assert.equal(options.body.has('code_verifier'), false);
      }
    } else {
      assert.equal(url, provider === 'discord' ? 'https://discord.com/api/v10/users/@me' : 'https://openidconnect.googleapis.com/v1/userinfo');
      assert.equal(options.headers.Authorization, `Bearer ${provider}-access`);
    }
    await hook(provider, isToken);
    return Response.json(isToken ? { access_token: provider + '-access' } : profiles[provider]);
  });
  return profiles;
}

test('Discord: identify only, ID dạng chuỗi, tên/avatar, cùng user khi đăng nhập lại', async t => {
  const f = fixture();
  const profiles = mockProviders(t);
  const login = await f.begin('discord');
  const flow = await f.authorize(login);
  assert.equal(flow.url.origin + flow.url.pathname, 'https://discord.com/oauth2/authorize');
  assert.equal(flow.url.searchParams.get('scope'), 'identify');
  assert.equal(flow.url.searchParams.get('prompt'), 'consent');
  assert.equal(flow.url.searchParams.get('response_type'), 'code');
  assert.equal((await f.request(flow.callback, { headers: flow.headers })).status, 200);
  const session = await (await f.check(login)).json();
  const user = await f.me(session.access_token);
  assert.equal(user.display_name, 'Discord Long');
  assert.deepEqual(user.providers, ['discord']);
  assert.equal(user.avatar_url, `https://cdn.discordapp.com/avatars/${profiles.discord.id}/${profiles.discord.avatar}.png`);
  profiles.discord.global_name = null;
  const again = await f.signIn('discord');
  assert.equal(again.user.id, user.id);
  assert.equal(again.user.display_name, 'long');
  assert.equal(f.env.DB.prepare('SELECT COUNT(*) AS n FROM users').first().n, 1);
});

test('Liên kết hai chiều giữ user_id; chỉ phiên gốc được hoàn tất; polling chỉ nhận một lần', async t => {
  mockProviders(t);
  for (const [first, second] of [['google', 'discord'], ['discord', 'google']]) {
    const f = fixture();
    const account = await f.signIn(first);
    const sameAccountOtherSession = await f.signIn(first);
    const linking = await f.begin(second, 'link', account.token);
    const form = await f.request(linking.login_url);
    assert.match(await form.text(), /Liên kết tài khoản/);
    assert.equal((await f.check(linking, account.token)).status, 202);
    assert.equal((await f.check(linking)).status, 401);
    assert.equal((await f.check(linking, sameAccountOtherSession.token)).status, 401);
    await f.complete(linking);
    assert.deepEqual((await f.me(account.token)).providers, [first]);
    const sessionsBefore = f.env.DB.prepare('SELECT COUNT(*) AS n FROM sessions').first().n;
    const responses = await Promise.all([f.check(linking, account.token), f.check(linking, account.token)]);
    assert.deepEqual(responses.map(response => response.status).sort(), [200, 410]);
    const result = await responses.find(response => response.status === 200).json();
    assert.deepEqual(result, { status: 'linked', provider: second });
    assert.equal(f.env.DB.prepare('SELECT COUNT(*) AS n FROM sessions').first().n, sessionsBefore);
    const linked = await f.me(account.token);
    assert.equal(linked.id, account.user.id);
    assert.equal(linked.display_name, account.user.display_name);
    assert.deepEqual(linked.providers, ['discord', 'google']);
    const alternateLogin = await f.signIn(second);
    assert.equal(alternateLogin.user.id, account.user.id);
    assert.equal(f.env.DB.prepare('SELECT COUNT(*) AS n FROM users').first().n, 1);
    const repeat = await f.begin(second, 'link', account.token);
    await f.complete(repeat);
    assert.equal((await f.check(repeat, account.token)).status, 200);
  }
});

test('Xung đột: không gộp hai user; không thay phương thức đã liên kết', async t => {
  const profiles = mockProviders(t);
  const f = fixture();
  const google = await f.signIn();
  const discord = await f.signIn('discord');
  const link = await f.begin('discord', 'link', google.token);
  await f.complete(link);
  const conflict = await f.check(link, google.token);
  assert.equal(conflict.status, 409);
  assert.deepEqual(await conflict.json(), { error: 'identity_conflict' });
  assert.equal((await f.check(link, google.token)).status, 410);
  assert.deepEqual((await f.me(google.token)).providers, ['google']);
  assert.equal((await f.signIn('discord')).user.id, discord.user.id);
  profiles.discord.id = '223456789012345678';
  const fresh = await f.begin('discord', 'link', google.token);
  await f.complete(fresh);
  assert.equal((await f.check(fresh, google.token)).status, 200);
  profiles.discord.id = '323456789012345678';
  const replace = await f.begin('discord', 'link', google.token);
  await f.complete(replace);
  assert.equal((await f.check(replace, google.token)).status, 409);
  assert.equal(f.env.DB.prepare("SELECT provider_user_id FROM identities WHERE user_id=? AND provider='discord'").bind(google.user.id).first().provider_user_id, '223456789012345678');
  assert.equal(f.env.DB.prepare('SELECT COUNT(*) AS n FROM users').first().n, 2);
});

test('Phiên liên kết hết hạn hoặc đăng xuất trong/sau OAuth không thêm identity', async t => {
  let hook = () => {};
  mockProviders(t, (...args) => hook(...args));
  for (const phase of ['during', 'after', 'expired']) {
    const f = fixture();
    const account = await f.signIn();
    const link = await f.begin('discord', 'link', account.token);
    if (phase === 'during') {
      hook = async (provider, isToken) => {
        if (provider === 'discord' && !isToken) await f.request('/auth/logout', { method: 'POST', headers: { Authorization: `Bearer ${account.token}` } });
      };
      const flow = await f.authorize(link);
      assert.equal((await f.request(flow.callback, { headers: flow.headers })).status, 400);
      hook = () => {};
    } else {
      await f.complete(link);
      if (phase === 'after') await f.request('/auth/logout', { method: 'POST', headers: { Authorization: `Bearer ${account.token}` } });
      else f.env.DB.prepare('UPDATE sessions SET expires_at=0').run();
    }
    assert.equal((await f.check(link, account.token)).status, 401);
    assert.equal(f.env.DB.prepare("SELECT COUNT(*) AS n FROM identities WHERE provider='discord'").first().n, 0);
    assert.equal((await f.post('/auth/start', { provider: 'discord', intent: 'link' }, account.token)).status, 401);
  }
});

test('Ràng buộc provider/state/cookie và Origin; từ chối dữ liệu client không hợp lệ', async t => {
  mockProviders(t);
  const f = fixture();
  for (const body of [null, [], { provider: 'github' }, { provider: {} }, { provider: '__proto__' }, { intent: 'merge' }]) {
    assert.equal((await f.post('/auth/start', body)).status, 400);
  }
  assert.equal((await f.post('/auth/start', { provider: 'discord', intent: 'link', user_id: 'someone' })).status, 401);
  const malformed = await f.request('/auth/start', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: '{' });
  assert.equal(malformed.status, 400);
  const login = await f.begin('discord');
  assert.equal((await f.request(login.login_url.replace('/discord?', '/google?'))).status, 400);
  assert.equal((await f.request(login.login_url, { method: 'POST', headers: { Origin: 'https://other.example' }, body: new URLSearchParams({ code: login.pairing_code }) })).status, 403);
  const flow = await f.authorize(login);
  assert.equal((await f.request(flow.callback.replace('/callback/discord?', '/callback/google?'), { headers: flow.headers })).status, 400);
  assert.equal((await f.request(flow.callback)).status, 400);
  assert.equal((await f.request(flow.callback.replace(/state=[^&]+/, 'state=' + 'a'.repeat(43)), { headers: flow.headers })).status, 400);
  assert.equal((await f.request(flow.callback, { headers: flow.headers })).status, 200);
  assert.equal((await f.request(flow.callback, { headers: flow.headers })).status, 400);
});

test('Huỷ/deny/hết hạn không hoàn tất liên kết, kể cả callback đang chờ HTTP', async t => {
  let hook = () => {};
  mockProviders(t, (...args) => hook(...args));
  for (const phase of ['before', 'during', 'ready', 'deny', 'expired']) {
    const f = fixture();
    const account = await f.signIn();
    const link = await f.begin('discord', 'link', account.token);
    const cancel = () => f.post('/auth/cancel', { poll_token: link.poll_token }, account.token);
    if (phase === 'before') {
      assert.equal((await cancel()).status, 200);
      assert.equal((await f.request(link.login_url)).status, 400);
    } else if (phase === 'during') {
      hook = async (provider, isToken) => { if (provider === 'discord' && !isToken) assert.equal((await cancel()).status, 200); };
      const flow = await f.authorize(link);
      assert.equal((await f.request(flow.callback, { headers: flow.headers })).status, 400);
      hook = () => {};
    } else if (phase === 'ready') {
      await f.complete(link);
      assert.equal((await f.post('/auth/cancel', { poll_token: link.poll_token })).status, 401);
      assert.equal((await cancel()).status, 200);
    } else if (phase === 'deny') {
      const flow = await f.authorize(link);
      assert.equal((await f.request(flow.callback.replace('code=test', 'error=access_denied'), { headers: flow.headers })).status, 400);
      assert.equal((await f.check(link, account.token)).status, 403);
    } else {
      await f.complete(link);
      f.env.DB.prepare('UPDATE login_requests SET expires_at=0').run();
    }
    if (phase !== 'deny') assert.equal((await f.check(link, account.token)).status, 410);
    assert.deepEqual((await f.me(account.token)).providers, ['google']);
  }
});

test('Huỷ đăng nhập đang chờ provider không tạo user/session mồ côi', async t => {
  const f = fixture();
  const login = await f.begin('discord');
  mockProviders(t, async (provider, isToken) => {
    if (provider === 'discord' && !isToken) assert.equal((await f.post('/auth/cancel', { poll_token: login.poll_token })).status, 200);
  });
  const flow = await f.authorize(login);
  assert.equal((await f.request(flow.callback, { headers: flow.headers })).status, 400);
  assert.equal(f.env.DB.prepare('SELECT COUNT(*) AS n FROM users').first().n, 0);
  assert.equal(f.env.DB.prepare('SELECT COUNT(*) AS n FROM identities').first().n, 0);
  assert.equal(f.env.DB.prepare('SELECT COUNT(*) AS n FROM sessions').first().n, 0);
});

test('Provider chưa cấu hình không chặn Google, /me hoặc logout', async t => {
  mockProviders(t);
  const f = fixture({ DISCORD_CLIENT_SECRET: undefined });
  const health = await (await f.request('/health')).json();
  assert.equal(health.providers.google.enabled, true);
  assert.equal(health.providers.discord.enabled, false);
  assert.equal(health.providers.discord.redirect_uri, origin + '/auth/callback/discord');
  assert.equal(health.redirect_uri, origin + '/auth/callback/google');
  assert.equal((await f.post('/auth/start', { provider: 'discord' })).status, 503);
  assert.equal((await f.request('/auth/discord?id=' + 'a'.repeat(43))).status, 503);
  const account = await f.signIn();
  f.env.GOOGLE_CLIENT_SECRET = undefined;
  assert.equal((await f.me(account.token)).id, account.user.id);
  assert.equal((await f.request('/auth/logout', { method: 'POST', headers: { Authorization: `Bearer ${account.token}` } })).status, 200);
  assert.equal((await f.request('/me', { headers: { Authorization: `Bearer ${account.token}` } })).status, 401);
});

test('Provider lỗi token/profile hoặc Discord ID sai không tạo user', async t => {
  const f = fixture();
  for (const phase of ['token', 'profile', 'id']) {
    t.mock.method(globalThis, 'fetch', async url => {
      if (url.endsWith('/token')) return phase === 'token' ? new Response('', { status: 400 }) : Response.json({ access_token: 'test' });
      return phase === 'profile' ? new Response('', { status: 503 }) : Response.json({ id: 123456789012345678, username: 'invalid-number' });
    });
    const login = await f.begin('discord');
    const flow = await f.authorize(login);
    assert.equal((await f.request(flow.callback, { headers: flow.headers })).status, 400);
    assert.equal((await f.check(login)).status, 403);
  }
  assert.equal(f.env.DB.prepare('SELECT COUNT(*) AS n FROM users').first().n, 0);
});

test('Migration giữ tài khoản, phiên và yêu cầu Google cũ; tiếp tục đăng nhập và liên kết được', async t => {
  const db = database(readFileSync(new URL('./fixtures/schema-v1.sql', import.meta.url), 'utf8'));
  const rawToken = 'a'.repeat(43);
  const tokenHash = Buffer.from(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(rawToken))).toString('base64url');
  db.exec(`INSERT INTO users VALUES('legacy','Old name',NULL,1,1);
    INSERT INTO identities VALUES('google','google-1','legacy');
    INSERT INTO login_requests(id,poll_hash,pairing_hash,status,expires_at) VALUES('old-request','old-poll','old-pairing','new',9999999999);`);
  db.prepare('INSERT INTO sessions VALUES(?,?,?)').bind(tokenHash, 'legacy', 9999999999).run();
  const f = fixture({ DB: db });
  assert.equal((await f.request('/health')).status, 500);
  db.exec(readFileSync(new URL('./migrations/0002_discord_linking.sql', import.meta.url), 'utf8'));
  assert.equal((await f.request('/health')).status, 200);
  const oldRequest = db.prepare("SELECT provider,intent FROM login_requests WHERE id='old-request'").first();
  assert.equal(oldRequest.provider, 'google');
  assert.equal(oldRequest.intent, 'login');
  assert.equal((await f.me(rawToken)).id, 'legacy');
  mockProviders(t);
  assert.equal((await f.signIn()).user.id, 'legacy');
  const link = await f.begin('discord', 'link', rawToken);
  await f.complete(link);
  assert.equal((await f.check(link, rawToken)).status, 200);
  assert.equal((await f.signIn('discord')).user.id, 'legacy');
});
