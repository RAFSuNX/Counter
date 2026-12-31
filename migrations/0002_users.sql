-- For crypt(), so passwords are stored as bcrypt hashes. No user is created here: seed them yourself.
CREATE EXTENSION IF NOT EXISTS pgcrypto;

CREATE TABLE users (
    username TEXT PRIMARY KEY,
    password_hash TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
