use anyhow::Result;
use serde_json::{json, Value};
use sqlx::{PgConnection, PgPool};

pub struct Photo {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
    /// pgvector text form: "[0.1,0.2,...]".
    pub embedding: String,
}

pub struct Batch {
    pub article_number: String,
    pub quantity: i32,
    pub unit_price: Option<String>,
    pub total_price: Option<String>,
    pub imported_on: String,
}

/// Who makes a change, and whether by hand ("app") or through the chat ("assistant").
#[derive(Clone, Copy)]
pub struct Actor<'a> {
    pub username: &'a str,
    pub via: &'static str,
}

/// Writes an activity entry. Pass the transaction of the change, so neither exists without the other.
async fn record(
    conn: &mut PgConnection,
    actor: Actor<'_>,
    action: &str,
    product: Option<(i64, &str)>,
    details: Value,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO activity (username, via, action, product_id, article_number, details)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(actor.username)
    .bind(actor.via)
    .bind(action)
    .bind(product.map(|p| p.0))
    .bind(product.map(|p| p.1))
    .bind(details)
    .execute(conn)
    .await?;
    Ok(())
}

/// Up to 50 entries, newest first. `kind` is the first word of the action, such as "import".
pub async fn activity(
    pool: &PgPool,
    before: Option<i64>,
    search: Option<&str>,
    kind: Option<&str>,
    product_id: Option<i64>,
) -> Result<Value> {
    Ok(sqlx::query_scalar(
        "SELECT COALESCE(json_agg(t ORDER BY t.id DESC), '[]') FROM (
           SELECT * FROM activity
           WHERE ($1::bigint IS NULL OR id < $1)
             AND ($2::text IS NULL OR strpos(upper(concat_ws(' ', article_number, username,
                     details->'before'->>'article_number')), upper($2)) > 0)
             AND ($3::text IS NULL OR split_part(action, '_', 1) = $3)
             AND ($4::bigint IS NULL OR product_id = $4)
           ORDER BY id DESC LIMIT 50
         ) t",
    )
    .bind(before)
    .bind(search)
    .bind(kind)
    .bind(product_id)
    .fetch_one(pool)
    .await?)
}

/// Records one import, creating the product if it is new, and adds the photo if one is given.
pub async fn add_batch(
    pool: &PgPool,
    actor: Actor<'_>,
    batch: Batch,
    photo: Option<Photo>,
) -> Result<Value> {
    let mut tx = pool.begin().await?;

    // The no-op update locks the row and returns its id; xmax is 0 only for a fresh insert.
    let (product_id, new_product): (i64, bool) = sqlx::query_as(
        "INSERT INTO products (article_number) VALUES ($1)
         ON CONFLICT (article_number) DO UPDATE SET article_number = EXCLUDED.article_number
         RETURNING id, xmax = 0",
    )
    .bind(&batch.article_number)
    .fetch_one(&mut *tx)
    .await?;

    let photo_id = match photo {
        Some(photo) => store_photo(&mut tx, &batch.article_number, photo).await?,
        None => None,
    };

    let mut saved: Value = sqlx::query_scalar(
        "WITH b AS (INSERT INTO batches (product_id, quantity, imported_on)
                    VALUES ($1, $2, $5::date) RETURNING *),
              p AS (INSERT INTO prices (batch_id, unit_price, total_price, basis)
                    SELECT id,
                           COALESCE($3::numeric, ROUND($4::numeric / quantity, 2)),
                           COALESCE($4::numeric, $3::numeric * quantity),
                           CASE WHEN $3::text IS NULL THEN 'total' ELSE 'unit' END
                    FROM b RETURNING *)
         SELECT json_build_object('batch_id', b.id, 'price_id', p.id, 'quantity', b.quantity,
             'unit_price', p.unit_price, 'total_price', p.total_price, 'imported_on', b.imported_on)
         FROM b, p",
    )
    .bind(product_id)
    .bind(batch.quantity)
    .bind(batch.unit_price)
    .bind(batch.total_price)
    .bind(batch.imported_on)
    .fetch_one(&mut *tx)
    .await?;

    saved["new_product"] = json!(new_product);
    saved["photo_id"] = json!(photo_id);
    let product = Some((product_id, batch.article_number.as_str()));
    record(
        &mut tx,
        actor,
        "import_added",
        product,
        json!({ "after": saved }),
    )
    .await?;
    tx.commit().await?;
    saved["product_id"] = json!(product_id);
    saved["article_number"] = json!(batch.article_number);
    Ok(saved)
}

/// New values for an import; None leaves a value as it is.
pub struct Changes {
    pub quantity: Option<i32>,
    pub unit_price: Option<String>,
    pub total_price: Option<String>,
    pub imported_on: Option<String>,
}

/// Edits an import and its price. The ids stay, so everything linked to them does too.
/// The result carries `before`, so the edit can be undone. None if there is no such import.
pub async fn update_batch(
    pool: &PgPool,
    actor: Actor<'_>,
    batch_id: i64,
    changes: Changes,
) -> Result<Option<Value>> {
    let mut tx = pool.begin().await?;

    let before: Option<Value> = sqlx::query_scalar(
        "SELECT json_build_object('product_id', pr.id, 'article_number', pr.article_number, 'quantity', b.quantity,
             'unit_price', p.unit_price, 'total_price', p.total_price, 'basis', p.basis,
             'imported_on', b.imported_on)
         FROM batches b JOIN prices p ON p.batch_id = b.id JOIN products pr ON pr.id = b.product_id
         WHERE b.id = $1 FOR UPDATE OF b, p",
    )
    .bind(batch_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(mut before) = before else {
        return Ok(None);
    };

    // A new price sets the other figure; with only a new quantity, the figure first given stays.
    let mut after: Value = sqlx::query_scalar(
        "WITH b AS (UPDATE batches SET quantity = COALESCE($2, quantity),
                        imported_on = COALESCE($3::date, imported_on)
                    WHERE id = $1 RETURNING *)
         UPDATE prices p SET
             basis = CASE WHEN $4::text IS NOT NULL THEN 'unit'
                          WHEN $5::text IS NOT NULL THEN 'total' ELSE p.basis END,
             unit_price = CASE
                 WHEN $4::text IS NOT NULL THEN $4::numeric
                 WHEN $5::text IS NOT NULL OR p.basis = 'total'
                     THEN ROUND(COALESCE($5::numeric, p.total_price) / b.quantity, 2)
                 ELSE p.unit_price END,
             total_price = CASE
                 WHEN $5::text IS NOT NULL THEN $5::numeric
                 WHEN $4::text IS NOT NULL OR p.basis = 'unit'
                     THEN COALESCE($4::numeric, p.unit_price) * b.quantity
                 ELSE p.total_price END,
             updated_at = NOW()
         FROM b WHERE p.batch_id = b.id
         RETURNING json_build_object('batch_id', b.id, 'price_id', p.id, 'quantity', b.quantity,
             'unit_price', p.unit_price, 'total_price', p.total_price, 'imported_on', b.imported_on)",
    )
    .bind(batch_id)
    .bind(changes.quantity)
    .bind(changes.imported_on)
    .bind(changes.unit_price)
    .bind(changes.total_price)
    .fetch_one(&mut *tx)
    .await?;

    let product_id = before["product_id"].take().as_i64().unwrap_or_default();
    let article_number = before["article_number"].take();
    let same = |key: &str| before[key] == after[key];
    if !["quantity", "unit_price", "total_price", "imported_on"]
        .into_iter()
        .all(same)
    {
        let product = Some((product_id, article_number.as_str().unwrap_or_default()));
        let details = json!({ "before": before, "after": after });
        record(&mut tx, actor, "import_edited", product, details).await?;
    }
    tx.commit().await?;
    after["article_number"] = article_number;
    after["before"] = before;
    Ok(Some(after))
}

pub enum Renamed {
    Done {
        from: String,
    },
    Missing,
    /// Another product already has that article number.
    Taken,
}

/// Changes a product's article number. Its imports and photos are linked by id and stay.
pub async fn rename_product(
    pool: &PgPool,
    actor: Actor<'_>,
    product_id: i64,
    article_number: &str,
) -> Result<Renamed> {
    let mut tx = pool.begin().await?;
    let from: Option<String> =
        sqlx::query_scalar("SELECT article_number FROM products WHERE id = $1 FOR UPDATE")
            .bind(product_id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some(from) = from else {
        return Ok(Renamed::Missing);
    };
    let taken: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM products WHERE article_number = $1 AND id <> $2)",
    )
    .bind(article_number)
    .bind(product_id)
    .fetch_one(&mut *tx)
    .await?;
    if taken {
        return Ok(Renamed::Taken);
    }
    sqlx::query("UPDATE products SET article_number = $2 WHERE id = $1")
        .bind(product_id)
        .bind(article_number)
        .execute(&mut *tx)
        .await?;
    if from != article_number {
        let details = json!({ "before": { "article_number": from }, "after": { "article_number": article_number } });
        let product = Some((product_id, article_number));
        record(&mut tx, actor, "article_renamed", product, details).await?;
    }
    tx.commit().await?;
    Ok(Renamed::Done { from })
}

/// Adds a photo next to the product's others; nothing is overwritten.
/// None if there is no such product or it already has this exact picture.
async fn store_photo(
    conn: &mut PgConnection,
    article_number: &str,
    photo: Photo,
) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar(
        "INSERT INTO product_photos (product_id, image, image_type, embedding)
         SELECT id, $2, $3, $4::vector FROM products p WHERE article_number = $1
           AND NOT EXISTS (SELECT 1 FROM product_photos f WHERE f.product_id = p.id AND f.image = $2)
         RETURNING id",
    )
    .bind(article_number)
    .bind(photo.bytes)
    .bind(photo.mime)
    .bind(photo.embedding)
    .fetch_optional(conn)
    .await?)
}

pub async fn add_photo(
    pool: &PgPool,
    actor: Actor<'_>,
    article_number: &str,
    photo: Photo,
) -> Result<Option<i64>> {
    let mut tx = pool.begin().await?;
    let Some(photo_id) = store_photo(&mut tx, article_number, photo).await? else {
        return Ok(None);
    };
    let product_id = sqlx::query_scalar("SELECT product_id FROM product_photos WHERE id = $1")
        .bind(photo_id)
        .fetch_one(&mut *tx)
        .await?;
    let details = json!({ "after": { "photo_id": photo_id } });
    record(
        &mut tx,
        actor,
        "photo_added",
        Some((product_id, article_number)),
        details,
    )
    .await?;
    tx.commit().await?;
    Ok(Some(photo_id))
}

pub async fn article_number(pool: &PgPool, product_id: i64) -> Result<Option<String>> {
    Ok(
        sqlx::query_scalar("SELECT article_number FROM products WHERE id = $1")
            .bind(product_id)
            .fetch_optional(pool)
            .await?,
    )
}

pub async fn delete_photo(pool: &PgPool, actor: Actor<'_>, photo_id: i64) -> Result<bool> {
    let mut tx = pool.begin().await?;
    let product: Option<(i64, String)> = sqlx::query_as(
        "DELETE FROM product_photos f USING products p
         WHERE f.id = $1 AND p.id = f.product_id RETURNING p.id, p.article_number",
    )
    .bind(photo_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((product_id, article_number)) = product else {
        return Ok(false);
    };
    let details = json!({ "before": { "photo_id": photo_id } });
    record(
        &mut tx,
        actor,
        "photo_deleted",
        Some((product_id, &article_number)),
        details,
    )
    .await?;
    tx.commit().await?;
    Ok(true)
}

/// Records something a user did that changes no stock, such as signing in.
pub async fn record_event(
    pool: &PgPool,
    actor: Actor<'_>,
    action: &str,
    details: Value,
) -> Result<()> {
    record(&mut *pool.acquire().await?, actor, action, None, details).await
}

/// Records a wrong password. A name that is no user is left out: people type passwords there by mistake.
pub async fn record_failed_sign_in(pool: &PgPool, username: &str) -> Result<()> {
    let known: Option<String> =
        sqlx::query_scalar("SELECT username FROM users WHERE username = $1")
            .bind(username)
            .fetch_optional(pool)
            .await?;
    let actor = Actor {
        username: known.as_deref().unwrap_or("unknown user"),
        via: "app",
    };
    record_event(pool, actor, "account_sign_in_failed", json!({})).await
}

/// Signs in: returns a new session token if the password is right.
pub async fn create_session(
    pool: &PgPool,
    username: &str,
    password: &str,
) -> Result<Option<String>> {
    sqlx::query("DELETE FROM sessions WHERE expires_at < NOW()")
        .execute(pool)
        .await?;
    Ok(sqlx::query_scalar(
        "WITH who AS (SELECT username FROM users
                      WHERE username = $1 AND password_hash = crypt($2, password_hash)),
              new AS (SELECT encode(gen_random_bytes(32), 'hex') AS token),
              saved AS (INSERT INTO sessions (token_hash, username, expires_at)
                        SELECT digest(new.token, 'sha256'), who.username, NOW() + INTERVAL '7 days'
                        FROM who, new)
         SELECT new.token FROM who, new",
    )
    .bind(username)
    .bind(password)
    .fetch_optional(pool)
    .await?)
}

/// Changes a password if the current one is right. The database then ends all that user's sessions.
pub async fn change_password(
    pool: &PgPool,
    actor: Actor<'_>,
    current: &str,
    new: &str,
) -> Result<bool> {
    let mut tx = pool.begin().await?;
    let result = sqlx::query(
        "UPDATE users SET password_hash = crypt($3, gen_salt('bf', 10))
         WHERE username = $1 AND password_hash = crypt($2, password_hash)",
    )
    .bind(actor.username)
    .bind(current)
    .bind(new)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Ok(false);
    }
    record(&mut tx, actor, "account_password_changed", None, json!({})).await?;
    tx.commit().await?;
    Ok(true)
}

/// Who a session token belongs to, if it is still valid.
pub async fn session_user(pool: &PgPool, token: &str) -> Result<Option<String>> {
    Ok(sqlx::query_scalar(
        "SELECT username FROM sessions
         WHERE token_hash = digest($1, 'sha256') AND expires_at > NOW()",
    )
    .bind(token)
    .fetch_optional(pool)
    .await?)
}

pub async fn delete_session(pool: &PgPool, actor: Actor<'_>, token: &str) -> Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM sessions WHERE token_hash = digest($1, 'sha256')")
        .bind(token)
        .execute(&mut *tx)
        .await?;
    record(&mut tx, actor, "account_signed_out", None, json!({})).await?;
    Ok(tx.commit().await?)
}

/// Totals and batches for one product, or for all of them.
// shortcut: returns everything at once; add paging when there are thousands of products.
pub async fn inventory(pool: &PgPool, article_number: Option<&str>) -> Result<Value> {
    Ok(sqlx::query_scalar(
        "SELECT COALESCE(json_agg(t ORDER BY t.article_number), '[]') FROM (
           SELECT p.id, p.article_number,
                  (SELECT COALESCE(json_agg(f.id ORDER BY f.id), '[]')
                   FROM product_photos f WHERE f.product_id = p.id) AS photos,
                  SUM(b.quantity) AS total_quantity,
                  SUM(c.total_price) AS total_cost,
                  ROUND(SUM(c.total_price) / SUM(b.quantity), 2) AS avg_unit_price,
                  MAX(b.imported_on) AS last_imported_on,
                  json_agg(json_build_object('batch_id', b.id, 'price_id', c.id,
                      'quantity', b.quantity, 'unit_price', c.unit_price,
                      'total_price', c.total_price, 'basis', c.basis, 'imported_on', b.imported_on)
                      ORDER BY b.imported_on DESC, b.id DESC) AS batches
           FROM products p JOIN batches b ON b.product_id = p.id
           JOIN prices c ON c.batch_id = b.id
           WHERE $1::text IS NULL OR p.article_number = $1
           GROUP BY p.id
         ) t",
    )
    .bind(article_number)
    .fetch_one(pool)
    .await?)
}

/// The 5 closest products and each one's closest photo. With `text`, article numbers
/// containing it come first; without it, only the picture counts.
// shortcut: compares against every photo; add a vector index past tens of thousands.
pub async fn search(
    pool: &PgPool,
    text: Option<&str>,
    embedding: &str,
) -> Result<Vec<(String, Option<i64>)>> {
    Ok(sqlx::query_as(
        "SELECT p.article_number, (array_agg(f.id ORDER BY d.distance NULLS LAST))[1]
         FROM products p
         LEFT JOIN product_photos f ON f.product_id = p.id
         -- vectors from a model with another size cannot be compared
         CROSS JOIN LATERAL (SELECT CASE WHEN vector_dims(f.embedding) = vector_dims($2::vector)
                                         THEN f.embedding <=> $2::vector END AS distance) d
         GROUP BY p.id
         HAVING strpos(p.article_number, upper($1)) > 0 OR min(d.distance) IS NOT NULL
         ORDER BY strpos(p.article_number, upper($1)) > 0 DESC, min(d.distance) NULLS LAST
         LIMIT 5",
    )
    .bind(text)
    .bind(embedding)
    .fetch_all(pool)
    .await?)
}

pub async fn photo(pool: &PgPool, photo_id: i64) -> Result<Option<(Vec<u8>, String)>> {
    Ok(
        sqlx::query_as("SELECT image, image_type FROM product_photos WHERE id = $1")
            .bind(photo_id)
            .fetch_optional(pool)
            .await?,
    )
}

/// Removes one import, and the product too if that was its last one.
pub async fn delete_batch(pool: &PgPool, actor: Actor<'_>, batch_id: i64) -> Result<bool> {
    let mut tx = pool.begin().await?;

    // Lock the product first so an import arriving at the same time is not cascaded away.
    let product: Option<(i64, String)> = sqlx::query_as(
        "SELECT id, article_number FROM products WHERE id = (SELECT product_id FROM batches WHERE id = $1) FOR UPDATE",
    )
    .bind(batch_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((product_id, article_number)) = product else {
        return Ok(false);
    };

    // None if someone else deleted it while this waited for the lock.
    let before: Option<Value> = sqlx::query_scalar(
        "WITH gone AS (DELETE FROM batches WHERE id = $1 RETURNING *)
         SELECT json_build_object('batch_id', b.id, 'price_id', c.id, 'quantity', b.quantity,
             'unit_price', c.unit_price, 'total_price', c.total_price, 'imported_on', b.imported_on,
             'photos', (SELECT count(*) FROM product_photos WHERE product_id = b.product_id))
         FROM gone b JOIN prices c ON c.batch_id = b.id",
    )
    .bind(batch_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(before) = before else {
        return Ok(false);
    };
    let product_deleted = sqlx::query(
        "DELETE FROM products WHERE id = $1
         AND NOT EXISTS (SELECT 1 FROM batches WHERE product_id = $1)",
    )
    .bind(product_id)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        > 0;

    let details = json!({ "before": before, "after": { "product_deleted": product_deleted } });
    record(
        &mut tx,
        actor,
        "import_deleted",
        Some((product_id, &article_number)),
        details,
    )
    .await?;
    tx.commit().await?;
    Ok(true)
}
