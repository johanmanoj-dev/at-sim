mod error;
mod etlab;
mod models;

use std::env;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::{
    extract::{Request, State},
    http::{header, HeaderValue},
    middleware::{self, Next},
    response::Response,
    routing::{get, post},
    Json, Router,
};
use serde::Serialize;
use tokio::sync::Semaphore;
use tower_http::{
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use crate::error::AppError;
use crate::models::{CalendarGrid, CalendarRequest, SyncRequest, SyncResponse};

const MAX_CONCURRENT_UPSTREAM: usize = 16;
const UPSTREAM_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok" })
}

fn validate_credentials(username: &str, password: &str) -> Result<(), AppError> {
    let trimmed = username.trim();
    if trimmed.is_empty() || password.is_empty() {
        return Err(AppError::BadRequest(
            "Username and password are required".into(),
        ));
    }
    if trimmed.len() > 128 || password.len() > 256 {
        return Err(AppError::BadRequest(
            "Credentials exceed allowed length".into(),
        ));
    }
    Ok(())
}

fn validate_optional_len(value: Option<&str>, name: &str, max_len: usize) -> Result<(), AppError> {
    if let Some(v) = value {
        if v.len() > max_len {
            return Err(AppError::BadRequest(format!("{name} exceeds allowed length")));
        }
    }
    Ok(())
}

async fn sync_handler(
    State(semaphore): State<Arc<Semaphore>>,
    Json(payload): Json<SyncRequest>,
) -> Result<Json<SyncResponse>, AppError> {
    validate_credentials(&payload.username, &payload.password)?;
    validate_optional_len(payload.semester.as_deref(), "semester", 32)?;
    validate_optional_len(payload.month.as_deref(), "month", 16)?;
    validate_optional_len(payload.year.as_deref(), "year", 16)?;

    let _permit = semaphore.try_acquire_owned().map_err(|_| {
        AppError::TooManyRequests("Server is busy; please try again shortly".into())
    })?;

    let data = tokio::time::timeout(
        UPSTREAM_REQUEST_TIMEOUT,
        etlab::client::sync_student_data(payload),
    )
    .await
    .map_err(|_| AppError::Upstream("Etlab sync timed out".into()))??;

    Ok(Json(data))
}

async fn calendar_handler(
    State(semaphore): State<Arc<Semaphore>>,
    Json(payload): Json<CalendarRequest>,
) -> Result<Json<CalendarGrid>, AppError> {
    validate_credentials(&payload.username, &payload.password)?;
    validate_optional_len(Some(&payload.semester), "semester", 32)?;
    validate_optional_len(Some(&payload.month), "month", 16)?;
    validate_optional_len(Some(&payload.year), "year", 16)?;

    let _permit = semaphore.try_acquire_owned().map_err(|_| {
        AppError::TooManyRequests("Server is busy; please try again shortly".into())
    })?;

    let grid = tokio::time::timeout(
        UPSTREAM_REQUEST_TIMEOUT,
        etlab::client::fetch_calendar_month(payload),
    )
    .await
    .map_err(|_| AppError::Upstream("Etlab calendar fetch timed out".into()))??;

    Ok(Json(grid))
}

async fn api_no_store(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    res.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, private"),
    );
    res
}

async fn security_headers(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    let headers = res.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::X_FRAME_OPTIONS,
        HeaderValue::from_static("SAMEORIGIN"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; connect-src 'self'; frame-ancestors 'self'; base-uri 'self'; form-action 'self'; object-src 'none'",
        ),
    );
    res
}

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "at_sim_backend=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let port: u16 = env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000);
    let dist_dir = env::var("FRONTEND_DIST").unwrap_or_else(|_| "./dist".into());
    let index_file = format!("{dist_dir}/index.html");

    let upstream_semaphore = Arc::new(Semaphore::new(MAX_CONCURRENT_UPSTREAM));

    let api_router = Router::new()
        .route("/health", get(health))
        .route("/sync", post(sync_handler))
        .route("/calendar", post(calendar_handler))
        .with_state(upstream_semaphore)
        .layer(middleware::from_fn(api_no_store));

    let app = Router::new()
        .nest("/api", api_router)
        .fallback_service(ServeDir::new(&dist_dir).fallback(ServeFile::new(index_file)))
        .layer(middleware::from_fn(security_headers))
        .layer(TraceLayer::new_for_http());

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!("at-sim listening on http://{addr}");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind TCP listener");
    axum::serve(listener, app)
        .await
        .expect("server error");
}
