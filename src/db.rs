use anyhow::Result;
use serde_json::{json, Value};
use sqlx::{PgConnection, PgPool};

pub struct Photo {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
    /// pgvector text form: "[0.1,0.2,...]".
    pub embedding: String,
}

pub struct Batch<'a> {
    pub article_number: &'a str,
    pub quantity: i32,
    pub unit_price: Option<String>,
    pub total_price: Option<String>,
    pub imported_on: &'a str,
}

/// Records one import, creating the product if it is new, and adds the photo if one is given.
pub async fn add_batch(pool: &PgPool, batch: Batch<'_>, photo: Option<Photo>) -> Result<Value> {
    let mut tx = pool.begin().await?;

    // The no-op update locks the row and returns its id; xmax is 0 only for a fresh insert.
    let (product_id, new_product): (i64, bool) = sqlx::query_as(
        "INSERT INTO products (article_number) VALUES ($1)
         ON CONFLICT (article_number) DO UPDATE SET article_number = EXCLUDED.article_number
         RETURNING id, xmax = 0",
    )
    .bind(batch.article_number)
    .fetch_one(&mut *tx)
    .await?;

    let photo_id = match photo {
        Some(photo) => store_photo(&mut tx, batch.article_number, photo).await?,
        None => None,
    };

    let mut saved: Value = sqlx::query_scalar(
        "INSERT INTO batches (product_id, quantity, unit_price, total_price, imported_on)
         VALUES ($1, $2,
                 COALESCE($3::numeric, ROUND($4::numeric / $2, 2)),
                 COALESCE($4::numeric, $3::numeric * $2),
                 $5::date)
         RETURNING json_build_object('batch_id', id, 'quantity', quantity,
             'unit_price', unit_price, 'total_price', total_price, 'imported_on', imported_on)",
    )
    .bind(product_id)
    .bind(batch.quantity)
    .bind(batch.unit_price)
    .bind(batch.total_price)
    .bind(batch.imported_on)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    saved["article_number"] = json!(batch.article_number);
    saved["new_product"] = json!(new_product);
    saved["photo_id"] = json!(photo_id);
    Ok(saved)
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

pub async fn add_photo(pool: &PgPool, article_number: &str, photo: Photo) -> Result<Option<i64>> {
    store_photo(&mut *pool.acquire().await?, article_number, photo).await
}

pub async fn delete_photo(pool: &PgPool, photo_id: i64) -> Result<bool> {
    let result = sqlx::query("DELETE FROM product_photos WHERE id = $1")
        .bind(photo_id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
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

pub async fn delete_session(pool: &PgPool, token: &str) -> Result<()> {
    sqlx::query("DELETE FROM sessions WHERE token_hash = digest($1, 'sha256')")
        .bind(token)
        .execute(pool)
        .await?;
    Ok(())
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
                  SUM(b.total_price) AS total_cost,
                  ROUND(SUM(b.total_price) / SUM(b.quantity), 2) AS avg_unit_price,
                  MAX(b.imported_on) AS last_imported_on,
                  json_agg(json_build_object('batch_id', b.id, 'quantity', b.quantity,
                      'unit_price', b.unit_price, 'total_price', b.total_price,
                      'imported_on', b.imported_on)
                      ORDER BY b.imported_on DESC, b.id DESC) AS batches
           FROM products p JOIN batches b ON b.product_id = p.id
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
pub async fn delete_batch(pool: &PgPool, batch_id: i64) -> Result<bool> {
    let mut tx = pool.begin().await?;

    // Lock the product first so an import arriving at the same time is not cascaded away.
    let product_id: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM products WHERE id = (SELECT product_id FROM batches WHERE id = $1) FOR UPDATE",
    )
    .bind(batch_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(product_id) = product_id else {
        return Ok(false);
    };

    let deleted = sqlx::query("DELETE FROM batches WHERE id = $1")
        .bind(batch_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    sqlx::query(
        "DELETE FROM products WHERE id = $1
         AND NOT EXISTS (SELECT 1 FROM batches WHERE product_id = $1)",
    )
    .bind(product_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(deleted > 0)
}
