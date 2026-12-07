mod error;
mod etlab;
mod models;

use std::env;
use std::net::SocketAddr;

use axum::{
    routing::{get, post},
    Json, Router,
};
use serde::Serialize;
use tower_http::{
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use crate::error::AppError;
use crate::models::{CalendarGrid, CalendarRequest, SyncRequest, SyncResponse};

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok" })
}

async fn sync_handler(Json(payload): Json<SyncRequest>) -> Result<Json<SyncResponse>, AppError> {
    let data = etlab::client::sync_student_data(payload).await?;
    Ok(Json(data))
}

async fn calendar_handler(
    Json(payload): Json<CalendarRequest>,
) -> Result<Json<CalendarGrid>, AppError> {
    let grid = etlab::client::fetch_calendar_month(payload).await?;
    Ok(Json(grid))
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

    let api_router = Router::new()
        .route("/health", get(health))
        .route("/sync", post(sync_handler))
        .route("/calendar", post(calendar_handler));

    let app = Router::new()
        .nest("/api", api_router)
        .fallback_service(ServeDir::new(&dist_dir).fallback(ServeFile::new(index_file)))
        .layer(CorsLayer::permissive())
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
