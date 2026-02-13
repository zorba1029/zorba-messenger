-- Add password-based authentication support (email/nickname + password login)

ALTER TABLE users ADD COLUMN email_hash VARCHAR(64) UNIQUE;
ALTER TABLE users ADD COLUMN password_hash TEXT;
ALTER TABLE users ADD COLUMN nickname VARCHAR(30) UNIQUE;
ALTER TABLE users ADD COLUMN registration_complete BOOLEAN NOT NULL DEFAULT FALSE;

CREATE UNIQUE INDEX idx_users_email_hash ON users (email_hash) WHERE email_hash IS NOT NULL;
CREATE UNIQUE INDEX idx_users_nickname ON users (nickname) WHERE nickname IS NOT NULL;

-- Existing users with display_name are considered registration-complete
UPDATE users SET registration_complete = TRUE WHERE display_name IS NOT NULL;
