use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub(crate) struct ActivityRow {
    pub(crate) timestamp: i64,
    pub(crate) process_name: String,
    pub(crate) is_idle: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct ActivityEntry {
    pub(crate) process_name: String,
    pub(crate) duration_minutes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct ActivitySummary {
    pub(crate) total_active_minutes: i64,
    pub(crate) entries: Vec<ActivityEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct RangeQuery {
    pub(crate) from: i64,
    pub(crate) to: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ErrorResponse {
    pub(crate) error: String,
}
