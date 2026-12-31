use crate::{agent, db, models::ChatRequest};
use axum::{
    extract::{DefaultBodyLimit, Extension, Path, Request, State},
    http::{header, HeaderMap, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{delete, get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use std::{sync::Arc, time::Duration};
use tokio::time::{sleep_until, Instant};

const SESSION_SECONDS: u32 = 7 * 24 * 60 * 60;
const AFTER_WRONG_PASSWORD: Duration = Duration::from_secs(1);

#[derive(Clone)]
pub struct App {
    pool: PgPool,
    llm: Arc<agent::Llm>,
    /// Held while checking a password; the value is when the next check may start.
    // shortcut: one queue for everyone, so a guessing attack also slows real logins; limit per IP at the proxy if that happens.
    login_gate: Arc<tokio::sync::Mutex<Instant>>,
}

impl App {
    pub fn new(pool: PgPool, llm: Arc<agent::Llm>) -> Self {
        Self {
            pool,
            llm,
            login_gate: Arc::new(tokio::sync::Mutex::new(Instant::now())),
        }
    }
}

/// The signed-in user, set by `require_session`.
#[derive(Clone)]
struct User(String);

pub fn router(app: App) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/api/me", get(me))
        .route("/api/logout", post(logout))
        .route("/api/inventory", get(inventory))
        .route("/api/photos/:id", get(photo).delete(delete_photo))
        .route("/api/batches/:id", delete(delete_batch))
        .route(
            "/api/chat",
            post(chat).layer(DefaultBodyLimit::max(10 * 1024 * 1024)),
        )
        .route_layer(middleware::from_fn_with_state(app.clone(), require_session))
        // Everything below is open without signing in.
        .route("/login", get(login_page))
        .route("/api/login", post(login))
        .route("/style.css", get(style))
        .route("/manifest.webmanifest", get(manifest))
        .route(
            "/icon-192.png",
            get(|| icon(include_bytes!("../static/icon-192.png"))),
        )
        .route(
            "/icon-512.png",
            get(|| icon(include_bytes!("../static/icon-512.png"))),
        )
        .route("/health", get(|| async { "ok" }))
        .with_state(app)
}

fn session_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .find_map(|pair| pair.trim().strip_prefix("session="))
        .filter(|token| !token.is_empty())
}

/// `Secure` only behind HTTPS, so signing in still works over plain HTTP on a local network.
fn session_cookie(headers: &HeaderMap, token: &str, max_age: u32) -> String {
    let https = headers
        .get("x-forwarded-proto")
        .is_some_and(|proto| proto == "https");
    let secure = if https { "; Secure" } else { "" };
    format!("session={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={max_age}{secure}")
}

async fn require_session(State(app): State<App>, mut request: Request, next: Next) -> Response {
    let user = match session_token(request.headers()) {
        Some(token) => db::session_user(&app.pool, token).await,
        None => Ok(None),
    };
    match user {
        Ok(Some(name)) => {
            request.extensions_mut().insert(User(name));
            next.run(request).await
        }
        Ok(None) if request.uri().path() == "/" => Redirect::to("/login").into_response(),
        Ok(None) => StatusCode::UNAUTHORIZED.into_response(),
        Err(error) => internal(error).into_response(),
    }
}

#[derive(Deserialize)]
struct Credentials {
    username: String,
    password: String,
}

async fn login(
    State(app): State<App>,
    headers: HeaderMap,
    Json(credentials): Json<Credentials>,
) -> Result<Response, StatusCode> {
    let mut next_check = app.login_gate.lock().await;
    sleep_until(*next_check).await;
    // Set before the check, so hanging up early does not skip the wait.
    *next_check = Instant::now() + AFTER_WRONG_PASSWORD;
    let token = db::create_session(&app.pool, &credentials.username, &credentials.password)
        .await
        .map_err(internal)?
        .ok_or(StatusCode::UNAUTHORIZED)?;
    *next_check = Instant::now();
    let cookie = session_cookie(&headers, &token, SESSION_SECONDS);
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response())
}

async fn logout(State(app): State<App>, headers: HeaderMap) -> Result<Response, StatusCode> {
    if let Some(token) = session_token(&headers) {
        db::delete_session(&app.pool, token)
            .await
            .map_err(internal)?;
    }
    let cookie = session_cookie(&headers, "", 0);
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response())
}

async fn me(Extension(User(username)): Extension<User>) -> Json<Value> {
    Json(json!({ "username": username }))
}

fn internal(error: anyhow::Error) -> StatusCode {
    tracing::error!("{error:#}");
    StatusCode::INTERNAL_SERVER_ERROR
}

async fn index() -> impl IntoResponse {
    // Not kept by the browser, so the back button after signing out shows nothing.
    (
        [(header::CACHE_CONTROL, "no-store")],
        Html(include_str!("../static/index.html")),
    )
}

async fn login_page() -> Html<&'static str> {
    Html(include_str!("../static/login.html"))
}

async fn style() -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "text/css; charset=utf-8"),
            // Stops Cloudflare and browsers serving old styling after a deploy.
            (header::CACHE_CONTROL, "no-cache"),
        ],
        include_str!("../static/style.css"),
    )
}

async fn manifest() -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "application/manifest+json"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        include_str!("../static/manifest.webmanifest"),
    )
}

async fn icon(bytes: &'static [u8]) -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "image/png")], bytes)
}

async fn inventory(State(app): State<App>) -> Result<Json<Value>, StatusCode> {
    db::inventory(&app.pool, None)
        .await
        .map(Json)
        .map_err(internal)
}

async fn photo(
    State(app): State<App>,
    Path(id): Path<i64>,
) -> Result<impl IntoResponse, StatusCode> {
    let (bytes, mime) = db::photo(&app.pool, id)
        .await
        .map_err(internal)?
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
            // A photo id never gets different bytes.
            (
                header::CACHE_CONTROL,
                "private, max-age=31536000, immutable".to_string(),
            ),
        ],
        bytes,
    ))
}

async fn delete_photo(
    State(app): State<App>,
    Path(id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    match db::delete_photo(&app.pool, id).await.map_err(internal)? {
        true => Ok(StatusCode::NO_CONTENT),
        false => Err(StatusCode::NOT_FOUND),
    }
}

async fn delete_batch(
    State(app): State<App>,
    Path(id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    match db::delete_batch(&app.pool, id).await.map_err(internal)? {
        true => Ok(StatusCode::NO_CONTENT),
        false => Err(StatusCode::NOT_FOUND),
    }
}

async fn chat(
    State(app): State<App>,
    Json(request): Json<ChatRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let (messages, photo) =
        agent::prepare(&request).map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    let answer = agent::run(&app.pool, &app.llm, &request.today, messages, photo)
        .await
        .map_err(|error| {
            tracing::error!("chat failed: {error:#}");
            (
                StatusCode::BAD_GATEWAY,
                "The AI request failed.".to_string(),
            )
        })?;
    Ok(Json(
        json!({ "reply": answer.reply, "saved": answer.saved, "matches": answer.matches }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_token_is_read_from_the_cookie_header() {
        let headers = |cookie: &str| {
            let mut headers = HeaderMap::new();
            headers.insert(header::COOKIE, cookie.parse().unwrap());
            headers
        };
        assert_eq!(
            session_token(&headers("a=1; session=abc; b=2")),
            Some("abc")
        );
        assert_eq!(session_token(&headers("session=")), None);
        assert_eq!(session_token(&headers("mysession=abc")), None);
    }
}
