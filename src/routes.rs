use axum::{
    Router, Json,
    extract::{State, Path},
    http::StatusCode,
    routing::{get, post},
};
use async_openai::{Client as OpenAIClient, types::{CreateChatCompletionRequestArgs, ChatCompletionRequestUserMessageArgs}};
use sqlx::PgPool;
use uuid::Uuid;
use crate::{db, models::{CreateProduct, StockAdjust, AiQuery}};

pub fn router() -> Router<PgPool> {
    Router::new()
        .route("/health", get(health))
        .route("/products", get(list_products).post(create_product))
        .route("/stock/{id}", get(get_stock))
        .route("/stock/adjust", post(adjust_stock))
        .route("/stock/summary", get(stock_summary))
        .route("/ai/query", post(ai_query))
}

async fn health() -> &'static str { "ok" }

async fn list_products(State(pool): State<PgPool>) -> Result<Json<serde_json::Value>, StatusCode> {
    db::list_products(&pool).await
        .map(|p| Json(serde_json::json!(p)))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn create_product(
    State(pool): State<PgPool>,
    Json(body): Json<CreateProduct>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    db::create_product(
        &pool, &body.name, &body.article_number,
        body.price_per_pcs, body.image_url.as_deref(), body.category.as_deref(),
    ).await
        .map(|p| Json(serde_json::json!(p)))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn get_stock(
    State(pool): State<PgPool>,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    db::get_stock(&pool, id).await
        .map(|s| Json(serde_json::json!(s)))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn adjust_stock(
    State(pool): State<PgPool>,
    Json(body): Json<StockAdjust>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    db::adjust_stock(&pool, body.product_id, body.delta, body.note.as_deref()).await
        .map(|s| Json(serde_json::json!(s)))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn stock_summary(State(pool): State<PgPool>) -> Result<Json<serde_json::Value>, StatusCode> {
    db::stock_summary(&pool).await
        .map(|s| Json(serde_json::json!(s)))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn ai_query(
    State(pool): State<PgPool>,
    Json(body): Json<AiQuery>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let summary = db::stock_summary(&pool).await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let prompt = format!(
        "You are a stock tracking assistant. Current inventory:\n{}\n\nUser question: {}",
        serde_json::to_string_pretty(&summary).unwrap_or_default(),
        body.question
    );

    let client = OpenAIClient::new(); // reads OPENAI_API_KEY from env
    let request = CreateChatCompletionRequestArgs::default()
        .model("gpt-4o-mini")
        .messages([ChatCompletionRequestUserMessageArgs::default()
            .content(prompt)
            .build()
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
            .into()])
        .build()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let response = client.chat().create(request).await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;

    let answer = response.choices.first()
        .and_then(|c| c.message.content.clone())
        .unwrap_or_else(|| "no response".into());

    Ok(Json(serde_json::json!({ "answer": answer })))
}
