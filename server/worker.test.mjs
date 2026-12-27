import test from 'node:test';
import assert from 'node:assert/strict';
import { DatabaseSync } from 'node:sqlite';
import { readFileSync } from 'node:fs';
import worker from './worker.js';

// Chạy SQL thật trong SQLite bộ nhớ; chỉ mô phỏng giao diện D1 và hai HTTP request Google.
function database() {
  const sql = new DatabaseSync(':memory:');
  sql.exec(readFileSync(new URL('./schema.sql', import.meta.url), 'utf8'));
  return {
    prepare(query) {
      const stmt = sql.prepare(query);
      return {
        args: [],
        bind(...args) { this.args = args; return this; },
        first() { return stmt.get(...this.args); },
        run() { return { meta: stmt.run(...this.args) }; },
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
