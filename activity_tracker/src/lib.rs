//! Activity Tracker: aktiv pəncərəni və istifadəçi fəallığını oxuyub
//! `ActivityEvent` kimi yayır.

mod logic;
mod platform;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use shared_types::ActivityEvent;
use tokio::sync::mpsc::Sender;
use tokio::time::{interval, MissedTickBehavior};
use tracing::{info, warn};

use crate::logic::{next_event, Snapshot, State};

/// Hazırda öndə olan pəncərə: (proses adı, başlıq).
pub fn active_window() -> Option<(String, String)> {
    platform::get_active_window().map(|w| (w.process_name, w.window_title))
}

/// Öndəki pəncərəni yalnız başlığı gözlənilən kimidirsə kiçildir.
pub fn minimize_window(title: &str) {
    if active_window().is_some_and(|(_, current)| current == title) {
        platform::minimize_foreground();
    }
}

/// Poll intervalı (millisaniyə).
pub const POLL_INTERVAL_MS: u64 = 1000;
/// Bu müddətdən çox hərəkətsiz qalan istifadəçi idle sayılır (millisaniyə).
pub const IDLE_THRESHOLD_MS: u64 = 60000;

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Modulun giriş nöqtəsi. Kanal bağlananda təmiz bitir.
pub async fn run(tx: Sender<ActivityEvent>) {
    info!("activity_tracker started");

    let mut ticker = interval(Duration::from_millis(POLL_INTERVAL_MS));
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);

    let mut prev: Option<State> = None;

    loop {
        ticker.tick().await;

        if tx.is_closed() {
            warn!("activity_tracker: channel closed, stopping");
            return;
        }

        // Aktiv pəncərə yoxdursa (məs. kilid ekranı) bu tick-i keçirik.
        let Some(win) = platform::get_active_window() else {
            continue;
        };

        // Idle oxunmasa, istifadəçini aktiv sayırıq.
        let idle_ms = platform::get_idle_duration_ms().unwrap_or(0);

        let snapshot = Snapshot {
            timestamp: now_millis(),
            process_name: win.process_name,
            window_title: win.window_title,
            idle_ms,
        };

        if let Some(event) = next_event(prev.as_ref(), &snapshot) {
            if tx.send(event).await.is_err() {
                warn!("activity_tracker: channel closed on send, stopping");
                return;
            }
        }

        prev = Some(State::from_snapshot(&snapshot));
    }
}
