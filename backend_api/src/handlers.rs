use axum::{
    extract::{rejection::QueryRejection, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use chrono::{Local, LocalResult};
use sqlx::SqlitePool;

use crate::{
    models::{ActivityRow, ActivitySummary, ErrorResponse, RangeQuery},
    summary::compute_summary,
};

pub(crate) struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
        }
    }

    fn internal(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: message.into(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(ErrorResponse {
                error: self.message,
            }),
        )
            .into_response()
    }
}

async fn fetch_and_compute(
    pool: &SqlitePool,
    from: i64,
    to: i64,
    now: i64,
) -> Result<ActivitySummary, ApiError> {
    let query_result = sqlx::query_as::<_, ActivityRow>(
        "SELECT timestamp, process_name, is_idle \
         FROM activity_log \
         WHERE timestamp >= ? AND timestamp <= ? \
         ORDER BY timestamp ASC",
    )
    .bind(from)
    .bind(to)
    .fetch_all(pool)
    .await;

    match query_result {
        Ok(rows) => Ok(compute_summary(&rows, to, now)),
        Err(sqlx::Error::Database(db_err)) if db_err.message().contains("no such table") => {
            tracing::warn!("activity_log table does not exist yet; returning empty summary");
            Ok(ActivitySummary {
                total_active_minutes: 0,
                entries: Vec::new(),
            })
        }
        Err(err) => {
            tracing::error!(error = %err, "Database query failed");
            Err(ApiError::internal("database query failed"))
        }
    }
}

pub(crate) async fn get_activity_today(
    State(pool): State<SqlitePool>,
) -> Result<Json<ActivitySummary>, ApiError> {
    let now_dt = Local::now();
    let now_ms = now_dt.timestamp_millis();

    let Some(midnight_naive) = now_dt.date_naive().and_hms_opt(0, 0, 0) else {
        return Err(ApiError::internal("failed to determine local midnight"));
    };

    let start_dt = match midnight_naive.and_local_timezone(Local) {
        LocalResult::Single(dt) => dt,
        LocalResult::Ambiguous(earliest, _) => earliest,
        LocalResult::None => {
            return Err(ApiError::internal(
                "local midnight is invalid in current timezone",
            ));
        }
    };

    let from_ms = start_dt.timestamp_millis();
    let summary = fetch_and_compute(&pool, from_ms, now_ms, now_ms).await?;
    Ok(Json(summary))
}

pub(crate) async fn get_activity_range(
    State(pool): State<SqlitePool>,
    query: Result<Query<RangeQuery>, QueryRejection>,
) -> Result<Json<ActivitySummary>, ApiError> {
    let Query(params) = match query {
        Ok(q) => q,
        Err(_) => {
            return Err(ApiError::bad_request(
                "query parameters 'from' and 'to' are required integers",
            ));
        }
    };

    if params.from > params.to {
        return Err(ApiError::bad_request(
            "'from' must be less than or equal to 'to'",
        ));
    }

    let now_ms = Local::now().timestamp_millis();
    let summary = fetch_and_compute(&pool, params.from, params.to, now_ms).await?;
    Ok(Json(summary))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    #[tokio::test]
    async fn integration_range_handler_with_in_memory_sqlite() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("in-memory sqlite should connect");

        sqlx::query(
            "CREATE TABLE activity_log (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp INTEGER NOT NULL,
                process_name TEXT NOT NULL,
                window_title TEXT NOT NULL,
                is_idle INTEGER NOT NULL,
                idle_duration_ms INTEGER
            )",
        )
        .execute(&pool)
        .await
        .expect("table creation should succeed");

        let now = Local::now().timestamp_millis();
        let t0 = now - 300_000;
        let t1 = now - 120_000;

        sqlx::query(
            "INSERT INTO activity_log (timestamp, process_name, window_title, is_idle, idle_duration_ms)
             VALUES (?, ?, ?, ?, ?), (?, ?, ?, ?, ?)",
        )
        .bind(t0)
        .bind("code.exe")
        .bind("main.rs")
        .bind(0_i64)
        .bind(Option::<i64>::None)
        .bind(t1)
        .bind("chrome.exe")
        .bind("Docs")
        .bind(0_i64)
        .bind(Option::<i64>::None)
        .execute(&pool)
        .await
        .expect("insert should succeed");

        let query = Ok(Query(RangeQuery { from: t0, to: now }));
        let result = get_activity_range(State(pool), query).await;

        let Json(summary) = match result {
            Ok(json) => json,
            Err(_) => panic!("handler returned unexpected error"),
        };

        assert_eq!(summary.total_active_minutes, 5);
        assert_eq!(summary.entries.len(), 2);
        assert_eq!(summary.entries[0].process_name, "code.exe");
        assert_eq!(summary.entries[0].duration_minutes, 3);
        assert_eq!(summary.entries[1].process_name, "chrome.exe");
        assert_eq!(summary.entries[1].duration_minutes, 2);
    }

    #[tokio::test]
    async fn integration_missing_table_returns_empty_summary() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("in-memory sqlite should connect");

        let result = get_activity_today(State(pool)).await;
        let Json(summary) = match result {
            Ok(json) => json,
            Err(_) => panic!("missing table should not fail"),
        };

        assert_eq!(summary.total_active_minutes, 0);
        assert!(summary.entries.is_empty());
    }

    #[tokio::test]
    async fn integration_invalid_range_returns_400() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("in-memory sqlite should connect");

        let query = Ok(Query(RangeQuery { from: 200, to: 100 }));
        let result = get_activity_range(State(pool), query).await;
        let Err(err) = result else {
            panic!("expected 400 error when from > to");
        };
        assert_eq!(err.status, StatusCode::BAD_REQUEST);
    }
}
