CREATE TABLE sessions (
    -- Only the hash is stored, so a copy of the database cannot be used to sign in.
    token_hash BYTEA PRIMARY KEY,
    username TEXT NOT NULL REFERENCES users(username) ON DELETE CASCADE ON UPDATE CASCADE,
    expires_at TIMESTAMPTZ NOT NULL
);

-- Changing a password signs that user out everywhere.
CREATE FUNCTION end_sessions() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    DELETE FROM sessions WHERE username = NEW.username;
    RETURN NEW;
END $$;

CREATE TRIGGER password_changed AFTER UPDATE OF password_hash ON users
    FOR EACH ROW EXECUTE FUNCTION end_sessions();
