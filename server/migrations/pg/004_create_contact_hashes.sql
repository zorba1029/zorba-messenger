-- Contact hash lookup for privacy-preserving contact sync
-- Client hashes all contacts (SHA-256(phone)) and sends batch to server
-- Server returns which hashes correspond to registered users
CREATE TABLE IF NOT EXISTS contact_hashes (
    phone_hash  VARCHAR(64) NOT NULL,
    user_id     UUID NOT NULL REFERENCES users(id),
    PRIMARY KEY (phone_hash)
);

CREATE INDEX IF NOT EXISTS idx_contact_hashes_user_id ON contact_hashes (user_id);
