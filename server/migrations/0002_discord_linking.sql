-- Existing Google database only. Run ONCE before deploying the new Worker.
-- New databases use schema.sql instead; do not run both files on a new DB.
ALTER TABLE login_requests ADD COLUMN provider TEXT NOT NULL DEFAULT 'google' CHECK(provider IN ('google','discord'));
ALTER TABLE login_requests ADD COLUMN intent TEXT NOT NULL DEFAULT 'login' CHECK(intent IN ('login','link'));
ALTER TABLE login_requests ADD COLUMN link_user_id TEXT REFERENCES users(id) ON DELETE CASCADE;
ALTER TABLE login_requests ADD COLUMN link_session_hash TEXT;
ALTER TABLE login_requests ADD COLUMN link_subject TEXT;
ALTER TABLE login_requests ADD COLUMN failure_code TEXT;
