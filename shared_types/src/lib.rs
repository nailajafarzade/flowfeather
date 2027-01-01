use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityEvent {
    pub timestamp: i64,
    pub process_name: String,
    pub window_title: String,
    pub is_idle: bool,
    pub idle_duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FocusSignal {
    pub timestamp: i64,
    pub process_name: String,
    pub window_title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockDecision {
    pub should_block: bool,
    pub reason: String,
    pub process_name: String,
    pub can_request_extra_time: bool,
}
