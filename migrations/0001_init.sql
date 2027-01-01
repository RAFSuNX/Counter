CREATE EXTENSION IF NOT EXISTS vector;
-- For crypt(), so passwords are stored as bcrypt hashes.
CREATE EXTENSION IF NOT EXISTS pgcrypto;

CREATE TABLE products (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    article_number TEXT NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- One row per import. A product's totals are the sums over its batches.
CREATE TABLE batches (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    product_id BIGINT NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    quantity INTEGER NOT NULL CHECK (quantity > 0),
    imported_on DATE NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX ON batches (product_id);

-- A price is its own record with its own id, linked to the import it belongs to.
CREATE TABLE prices (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    batch_id BIGINT NOT NULL UNIQUE REFERENCES batches(id) ON DELETE CASCADE,
    unit_price NUMERIC(14, 2) NOT NULL CHECK (unit_price >= 0),
    total_price NUMERIC(14, 2) NOT NULL CHECK (total_price >= 0),
    -- Which of the two was given; that one stays fixed when the quantity is edited.
    basis TEXT NOT NULL CHECK (basis IN ('unit', 'total')),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE product_photos (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    product_id BIGINT NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    image BYTEA NOT NULL,
    image_type TEXT NOT NULL,
    -- Embedding of the picture itself. No fixed size, so the embedding model can be changed.
    embedding vector NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX ON product_photos (product_id);

-- No user is created here: seed them yourself.
CREATE TABLE users (
    username TEXT PRIMARY KEY,
    password_hash TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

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

-- Who changed what, and when. Names and values are copied, not linked, so an
-- entry stays readable after the record or the user is renamed or deleted.
CREATE TABLE activity (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    happened_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    username TEXT NOT NULL,
    via TEXT NOT NULL CHECK (via IN ('app', 'assistant')),
    action TEXT NOT NULL,
    product_id BIGINT,
    article_number TEXT,
    -- {"before": {...}, "after": {...}}
    details JSONB NOT NULL
);

CREATE INDEX activity_product ON activity (product_id, id);

CREATE FUNCTION activity_is_final() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'activity entries cannot be changed or deleted';
END $$;

CREATE TRIGGER activity_is_final BEFORE UPDATE OR DELETE ON activity
    FOR EACH ROW EXECUTE FUNCTION activity_is_final();
