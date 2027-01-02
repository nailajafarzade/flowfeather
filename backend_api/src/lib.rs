mod handlers;
mod models;
mod summary;

use axum::{
    http::{HeaderValue, Method},
    routing::get,
    Router,
};
use sqlx::SqlitePool;
use tower_http::cors::{AllowOrigin, CorsLayer};

const BIND_ADDR: &str = "127.0.0.1:14200";

fn is_allowed_origin(origin: &HeaderValue) -> bool {
    let Ok(raw) = origin.to_str() else {
        return false;
    };

    let without_scheme = if let Some(rest) = raw.strip_prefix("http://") {
        rest
    } else if let Some(rest) = raw.strip_prefix("https://") {
        rest
    } else {
        return false;
    };

    let host = match without_scheme.split_once(':') {
        Some((h, port)) => {
            if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
                return false;
            }
            h
        }
        None => without_scheme,
    };

    host == "localhost" || host == "127.0.0.1" || host == "tauri.localhost"
}

pub async fn run(pool: SqlitePool) {
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(|origin, _| is_allowed_origin(origin)))
        .allow_methods([Method::GET]);

    let app = Router::new()
        .route("/api/activity/today", get(handlers::get_activity_today))
        .route("/api/activity/range", get(handlers::get_activity_range))
        .layer(cors)
        .with_state(pool);

    let listener = match tokio::net::TcpListener::bind(BIND_ADDR).await {
        Ok(listener) => listener,
        Err(err) => {
            tracing::error!(address = BIND_ADDR, error = %err, "Failed to bind Backend API server");
            return;
        }
    };

    tracing::info!(address = BIND_ADDR, "Backend API listening");

    if let Err(err) = axum::serve(listener, app).await {
        tracing::error!(address = BIND_ADDR, error = %err, "Backend API server terminated with error");
    }
}
