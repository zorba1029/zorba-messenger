-- Migration 008: Add masked phone/email columns for display purposes
-- These store partially redacted versions for UI display (e.g., +1***7890, t***@example.com)

ALTER TABLE users ADD COLUMN phone_masked VARCHAR(20);
ALTER TABLE users ADD COLUMN email_masked VARCHAR(100);
