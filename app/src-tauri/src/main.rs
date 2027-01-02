// Flowfeather masaüstü tətbiqinin giriş nöqtəsi.
// Startup sırası: DB aç -> Backend API -> Focus Engine -> Event Aggregator -> Activity Tracker.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use tauri::Manager;

fn db_path() -> std::path::PathBuf {
    let mut dir = dirs::data_dir().expect("data dir tapılmadı");
    dir.push("Flowfeather");
    std::fs::create_dir_all(&dir).expect("data qovluğu yaradıla bilmədi");
    dir.push("flowfeather.db");
    dir
}

#[tauri::command]
fn active_window() -> Option<(String, String)> {
    activity_tracker::active_window()
}

#[tauri::command]
fn minimize_window(title: String) {
    activity_tracker::minimize_window(&title);
}

fn main() {
    tracing_subscriber::fmt::init();

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![active_window, minimize_window])
        .setup(|app| {
            let app_handle = app.handle().clone();

            tauri::async_runtime::spawn(async move {
                let path = db_path();
                tracing::info!(?path, "flowfeather: opening database");

                let opts = SqliteConnectOptions::new()
                    .filename(&path)
                    .create_if_missing(true)
                    .journal_mode(SqliteJournalMode::Wal)
                    .synchronous(SqliteSynchronous::Normal);

                let pool = match SqlitePoolOptions::new()
                    .max_connections(5)
                    .connect_with(opts)
                    .await
                {
                    Ok(pool) => pool,
                    Err(e) => {
                        tracing::error!("flowfeather: DB açıla bilmədi: {e}");
                        return;
                    }
                };

                // 1) Backend API (HTTP server, dashboard üçün)
                tauri::async_runtime::spawn(backend_api::run(pool.clone()));

                // 2) Focus Engine (block-decision event-lərini Tauri pəncərəsinə yayır)
                let (focus_tx, focus_rx) = tokio::sync::mpsc::channel(64);
                tauri::async_runtime::spawn(focus_engine::run(focus_rx, pool.clone(), app_handle.clone()));

                // 3) Event Aggregator (tracker-dən gələn event-ləri DB-yə yazır, fast path ilə Focus Engine-ə ötürür)
                let (activity_tx, activity_rx) = tokio::sync::mpsc::channel(64);
                tauri::async_runtime::spawn(event_aggregator::run(activity_rx, pool.clone(), focus_tx));

                // 4) Activity Tracker (aktiv pəncərəni oxuyur)
                tauri::async_runtime::spawn(activity_tracker::run(activity_tx));

                tracing::info!("flowfeather: bütün modullar başladıldı");
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
