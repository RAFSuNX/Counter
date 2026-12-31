use sqlx::PgPool;
use uuid::Uuid;
use anyhow::Result;
use bigdecimal::BigDecimal;
use std::str::FromStr;
use crate::models::{Product, StockLevel, StockEvent};

pub async fn list_products(pool: &PgPool) -> Result<Vec<Product>> {
    Ok(sqlx::query_as!(Product, "SELECT * FROM products ORDER BY created_at DESC")
        .fetch_all(pool)
        .await?)
}

pub async fn create_product(
    pool: &PgPool,
    name: &str,
    article_number: &str,
    price_per_pcs: f64,
    image_url: Option<&str>,
    category: Option<&str>,
) -> Result<Product> {
    let price = BigDecimal::from_str(&price_per_pcs.to_string())?;
    Ok(sqlx::query_as!(
        Product,
        "INSERT INTO products (id, name, article_number, price_per_pcs, image_url, category, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, NOW()) RETURNING *",
        Uuid::new_v4(), name, article_number, price, image_url, category
    ).fetch_one(pool).await?)
}

pub async fn get_stock(pool: &PgPool, product_id: Uuid) -> Result<Option<StockLevel>> {
    Ok(sqlx::query_as!(StockLevel, "SELECT * FROM stock_levels WHERE product_id = $1", product_id)
        .fetch_optional(pool)
        .await?)
}

pub async fn adjust_stock(pool: &PgPool, product_id: Uuid, delta: i32, note: Option<&str>) -> Result<StockLevel> {
    let mut tx = pool.begin().await?;

    sqlx::query!(
        "INSERT INTO stock_events (id, product_id, delta, note, created_at) VALUES ($1, $2, $3, $4, NOW())",
        Uuid::new_v4(), product_id, delta, note
    ).execute(&mut *tx).await?;

    let level = sqlx::query_as!(
        StockLevel,
        r#"INSERT INTO stock_levels (id, product_id, quantity, updated_at)
           VALUES ($1, $2, $3, NOW())
           ON CONFLICT (product_id) DO UPDATE
           SET quantity = stock_levels.quantity + $3, updated_at = NOW()
           RETURNING *"#,
        Uuid::new_v4(), product_id, delta
    ).fetch_one(&mut *tx).await?;

    tx.commit().await?;
    Ok(level)
}

pub async fn stock_summary(pool: &PgPool) -> Result<Vec<serde_json::Value>> {
    Ok(sqlx::query!(
        r#"SELECT p.name, p.article_number, p.price_per_pcs, p.category,
                  COALESCE(s.quantity, 0) as quantity
           FROM products p LEFT JOIN stock_levels s ON p.id = s.product_id
           ORDER BY p.name"#
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|r| serde_json::json!({
        "name": r.name,
        "article_number": r.article_number,
        "price_per_pcs": r.price_per_pcs,
        "category": r.category,
        "quantity": r.quantity
    }))
    .collect())
}
