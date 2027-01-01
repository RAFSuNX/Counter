use crate::{
    agent, db,
    models::{self, ChatRequest, ImportEdit, StockEntry},
};
use axum::{
    extract::{DefaultBodyLimit, Extension, Path, Query, Request, State},
    http::{header, HeaderMap, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{delete, get, patch, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use std::{sync::Arc, time::Duration};
use tokio::time::{sleep_until, Instant};

const SESSION_SECONDS: u32 = 7 * 24 * 60 * 60;
const AFTER_WRONG_PASSWORD: Duration = Duration::from_secs(1);
const MAX_BODY: usize = 10 * 1024 * 1024;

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

impl User {
    fn actor(&self) -> db::Actor<'_> {
        db::Actor {
            username: &self.0,
            via: "app",
        }
    }
}

pub fn router(app: App) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/api/me", get(me))
        .route("/api/logout", post(logout))
        .route("/api/inventory", get(inventory))
        .route("/api/activity", get(activity))
        .route("/api/exports/:list", post(export))
        .route("/api/photos/:id", get(photo).delete(delete_photo))
        .route("/api/password", post(change_password))
        .route("/api/batches", post(add_batch))
        .route("/api/products/:id/photos", post(add_photo))
        .route("/api/batches/:id", delete(delete_batch).patch(update_batch))
        .route("/api/products/:id", patch(rename_product))
        .route("/api/chat", post(chat))
        .route_layer(middleware::from_fn_with_state(app.clone(), require_session))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        // Everything below is open without signing in.
        .route("/login", get(login_page))
        .route("/api/login", post(login))
        .route(
            "/style.css",
            get(|| {
                asset(
                    "text/css; charset=utf-8",
                    include_str!("../static/style.css"),
                )
            }),
        )
        .route(
            "/logo.svg",
            get(|| asset("image/svg+xml", include_str!("../static/logo.svg"))),
        )
        .route(
            "/lang.js",
            get(|| {
                asset(
                    "text/javascript; charset=utf-8",
                    include_str!("../static/lang.js"),
                )
            }),
        )
        .route(
            "/fonts/geist.woff2",
            get(|| font(include_bytes!("../static/fonts/geist.woff2"))),
        )
        .route(
            "/fonts/anek-bangla.woff2",
            get(|| font(include_bytes!("../static/fonts/anek-bangla.woff2"))),
        )
        .route(
            "/app.js",
            get(|| {
                asset(
                    "text/javascript; charset=utf-8",
                    include_str!("../static/app.js"),
                )
            }),
        )
        .route(
            "/manifest.webmanifest",
            get(|| {
                asset(
                    "application/manifest+json",
                    include_str!("../static/manifest.webmanifest"),
                )
            }),
        )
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
        .map_err(internal)?;
    let Some(token) = token else {
        db::record_failed_sign_in(&app.pool, &credentials.username)
            .await
            .map_err(internal)?;
        return Err(StatusCode::UNAUTHORIZED);
    };
    *next_check = Instant::now();
    let user = User(credentials.username);
    db::record_event(&app.pool, user.actor(), "account_signed_in", json!({}))
        .await
        .map_err(internal)?;
    let cookie = session_cookie(&headers, &token, SESSION_SECONDS);
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response())
}

async fn logout(
    State(app): State<App>,
    Extension(user): Extension<User>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    if let Some(token) = session_token(&headers) {
        db::delete_session(&app.pool, user.actor(), token)
            .await
            .map_err(internal)?;
    }
    let cookie = session_cookie(&headers, "", 0);
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response())
}

#[derive(Deserialize)]
struct NewPassword {
    current: String,
    new: String,
}

async fn change_password(
    State(app): State<App>,
    Extension(user): Extension<User>,
    headers: HeaderMap,
    Json(body): Json<NewPassword>,
) -> Result<Response, (StatusCode, String)> {
    let refuse = |text: &str| Err((StatusCode::BAD_REQUEST, text.to_string()));
    if body.new.chars().count() < 10 {
        return refuse("The new password needs at least 10 characters.");
    }
    // bcrypt ignores everything after 72 bytes.
    if body.new.len() > 72 {
        return refuse("The new password is too long.");
    }
    {
        let mut next_check = app.login_gate.lock().await;
        sleep_until(*next_check).await;
        *next_check = Instant::now() + AFTER_WRONG_PASSWORD;
        if !db::change_password(&app.pool, user.actor(), &body.current, &body.new)
            .await
            .map_err(failed)?
        {
            return refuse("The current password is wrong.");
        }
        *next_check = Instant::now();
    }
    // Every session was ended, so this browser gets a new one.
    let token = db::create_session(&app.pool, &user.0, &body.new)
        .await
        .map_err(failed)?
        .ok_or((StatusCode::UNAUTHORIZED, "Sign in again.".to_string()))?;
    let cookie = session_cookie(&headers, &token, SESSION_SECONDS);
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

/// A text file of the page. Always revalidated, so Cloudflare and browsers never mix versions.
async fn asset(content_type: &'static str, body: &'static str) -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        body,
    )
}

async fn font(bytes: &'static [u8]) -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "font/woff2"),
            (header::CACHE_CONTROL, "public, max-age=31536000"),
        ],
        bytes,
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

#[derive(Deserialize)]
struct ActivityFilter {
    before: Option<i64>,
    search: Option<String>,
    kind: Option<String>,
    product: Option<i64>,
}

async fn activity(
    State(app): State<App>,
    Query(filter): Query<ActivityFilter>,
) -> Result<Json<Value>, StatusCode> {
    db::activity(
        &app.pool,
        filter.before,
        filter.search.as_deref(),
        filter.kind.as_deref(),
        filter.product,
    )
    .await
    .map(Json)
    .map_err(internal)
}

/// The page builds the CSV file itself; this only puts the export in the activity log.
async fn export(
    State(app): State<App>,
    Extension(user): Extension<User>,
    Path(list): Path<String>,
) -> Result<StatusCode, StatusCode> {
    let action = match list.as_str() {
        "products" => "export_products",
        "imports" => "export_imports",
        _ => return Err(StatusCode::NOT_FOUND),
    };
    db::record_event(&app.pool, user.actor(), action, json!({}))
        .await
        .map_err(internal)?;
    Ok(StatusCode::NO_CONTENT)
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
    Extension(user): Extension<User>,
    Path(id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    match db::delete_photo(&app.pool, user.actor(), id)
        .await
        .map_err(internal)?
    {
        true => Ok(StatusCode::NO_CONTENT),
        false => Err(StatusCode::NOT_FOUND),
    }
}

fn bad_request(error: anyhow::Error) -> (StatusCode, String) {
    (StatusCode::BAD_REQUEST, error.to_string())
}

fn failed(error: anyhow::Error) -> (StatusCode, String) {
    (internal(error), "Something went wrong.".to_string())
}

/// Embeds an uploaded data URL. Nothing is written if that fails.
async fn upload(app: &App, data_url: &str) -> Result<db::Photo, (StatusCode, String)> {
    let image = models::image(data_url).map_err(bad_request)?;
    app.llm.embed_photo(image).await.map_err(|error| {
        tracing::error!("photo upload failed: {error:#}");
        (
            StatusCode::BAD_GATEWAY,
            "The photo service did not answer, so nothing was saved. Try again.".to_string(),
        )
    })
}

/// The stock form: the same entry the assistant records, plus an optional photo.
#[derive(Deserialize)]
struct StockForm {
    #[serde(flatten)]
    entry: StockEntry,
    today: String,
    image: Option<String>,
}

async fn add_batch(
    State(app): State<App>,
    Extension(user): Extension<User>,
    Json(form): Json<StockForm>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let batch = form.entry.checked(&form.today).map_err(bad_request)?;
    let photo = match &form.image {
        Some(data_url) => Some(upload(&app, data_url).await?),
        None => None,
    };
    db::add_batch(&app.pool, user.actor(), batch, photo)
        .await
        .map(Json)
        .map_err(failed)
}

#[derive(Deserialize)]
struct PhotoForm {
    image: String,
}

async fn add_photo(
    State(app): State<App>,
    Extension(user): Extension<User>,
    Path(id): Path<i64>,
    Json(form): Json<PhotoForm>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let article_number = db::article_number(&app.pool, id)
        .await
        .map_err(failed)?
        .ok_or((StatusCode::NOT_FOUND, "No such product.".to_string()))?;
    let photo = upload(&app, &form.image).await?;
    let photo_id = db::add_photo(&app.pool, user.actor(), &article_number, photo)
        .await
        .map_err(failed)?
        .ok_or((
            StatusCode::CONFLICT,
            "This product already has that photo.".to_string(),
        ))?;
    Ok(Json(json!({ "photo_id": photo_id })))
}

async fn update_batch(
    State(app): State<App>,
    Extension(user): Extension<User>,
    Path(id): Path<i64>,
    Json(edit): Json<ImportEdit>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let changes = edit.checked().map_err(bad_request)?;
    db::update_batch(&app.pool, user.actor(), id, changes)
        .await
        .map_err(failed)?
        .map(Json)
        .ok_or((StatusCode::NOT_FOUND, "No such import.".to_string()))
}

#[derive(Deserialize)]
struct Rename {
    article_number: String,
}

async fn rename_product(
    State(app): State<App>,
    Extension(user): Extension<User>,
    Path(id): Path<i64>,
    Json(body): Json<Rename>,
) -> Result<StatusCode, (StatusCode, String)> {
    let article_number = models::article_number(&body.article_number).map_err(bad_request)?;
    match db::rename_product(&app.pool, user.actor(), id, &article_number)
        .await
        .map_err(failed)?
    {
        db::Renamed::Done { .. } => Ok(StatusCode::NO_CONTENT),
        db::Renamed::Missing => Err((StatusCode::NOT_FOUND, "No such product.".to_string())),
        db::Renamed::Taken => Err((
            StatusCode::CONFLICT,
            "Another product already has that article number.".to_string(),
        )),
    }
}

async fn delete_batch(
    State(app): State<App>,
    Extension(user): Extension<User>,
    Path(id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    match db::delete_batch(&app.pool, user.actor(), id)
        .await
        .map_err(internal)?
    {
        true => Ok(StatusCode::NO_CONTENT),
        false => Err(StatusCode::NOT_FOUND),
    }
}

async fn chat(
    State(app): State<App>,
    Extension(user): Extension<User>,
    Json(request): Json<ChatRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let (messages, photo) =
        agent::prepare(&request).map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    let asked = request.messages.last().map_or("", |m| m.text.as_str());
    let details = json!({ "after": {
        "message": asked.chars().take(500).collect::<String>(),
        "with_photo": request.messages.last().is_some_and(|m| m.image.is_some()),
    } });
    db::record_event(&app.pool, user.actor(), "assistant_asked", details)
        .await
        .map_err(failed)?;
    let answer = agent::run(
        &app.pool,
        &user.0,
        &app.llm,
        &request.today,
        messages,
        photo,
    )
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
