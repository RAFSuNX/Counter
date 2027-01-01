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
