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

INSERT INTO prices (batch_id, unit_price, total_price, basis)
SELECT id, unit_price, total_price,
       CASE WHEN unit_price * quantity = total_price THEN 'unit' ELSE 'total' END
FROM batches;

ALTER TABLE batches DROP COLUMN unit_price, DROP COLUMN total_price;
