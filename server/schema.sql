PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS users (
  id TEXT PRIMARY KEY NOT NULL,
  display_name TEXT NOT NULL,
  avatar_url TEXT,
  created_at INTEGER NOT NULL,
  last_login_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS identities (
  provider TEXT NOT NULL,
  provider_user_id TEXT NOT NULL,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  PRIMARY KEY (provider, provider_user_id),
  UNIQUE (user_id, provider)
);

CREATE TABLE IF NOT EXISTS login_requests (
  id TEXT PRIMARY KEY NOT NULL,
  poll_hash TEXT UNIQUE NOT NULL,
  pairing_hash TEXT NOT NULL,
  attempts INTEGER NOT NULL DEFAULT 0,
  state_hash TEXT UNIQUE,
  browser_hash TEXT,
  verifier TEXT,
  provider TEXT NOT NULL DEFAULT 'google' CHECK(provider IN ('google','discord')),
  intent TEXT NOT NULL DEFAULT 'login' CHECK(intent IN ('login','link')),
  link_user_id TEXT REFERENCES users(id) ON DELETE CASCADE,
  link_session_hash TEXT,
  link_subject TEXT,
  failure_code TEXT,
  status TEXT NOT NULL CHECK(status IN ('new','open','processing','ready','failed')),
  user_id TEXT REFERENCES users(id) ON DELETE CASCADE,
  expires_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS login_expiry ON login_requests(expires_at);

CREATE TABLE IF NOT EXISTS sessions (
  token_hash TEXT PRIMARY KEY NOT NULL,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  expires_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS session_expiry ON sessions(expires_at);
CREATE INDEX IF NOT EXISTS session_user ON sessions(user_id);
