-- Snapshot of the deployed Google-only schema, used to verify migration compatibility.
PRAGMA foreign_keys = ON;
CREATE TABLE users (
  id TEXT PRIMARY KEY NOT NULL,
  display_name TEXT NOT NULL,
  avatar_url TEXT,
  created_at INTEGER NOT NULL,
  last_login_at INTEGER NOT NULL
);
CREATE TABLE identities (
  provider TEXT NOT NULL,
  provider_user_id TEXT NOT NULL,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  PRIMARY KEY (provider, provider_user_id),
  UNIQUE (user_id, provider)
);
CREATE TABLE login_requests (
  id TEXT PRIMARY KEY NOT NULL,
  poll_hash TEXT UNIQUE NOT NULL,
  pairing_hash TEXT NOT NULL,
  attempts INTEGER NOT NULL DEFAULT 0,
  state_hash TEXT UNIQUE,
  browser_hash TEXT,
  verifier TEXT,
  status TEXT NOT NULL CHECK(status IN ('new','open','processing','ready','failed')),
  user_id TEXT REFERENCES users(id) ON DELETE CASCADE,
  expires_at INTEGER NOT NULL
);
CREATE INDEX login_expiry ON login_requests(expires_at);
CREATE TABLE sessions (
  token_hash TEXT PRIMARY KEY NOT NULL,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  expires_at INTEGER NOT NULL
);
CREATE INDEX session_expiry ON sessions(expires_at);
CREATE INDEX session_user ON sessions(user_id);
