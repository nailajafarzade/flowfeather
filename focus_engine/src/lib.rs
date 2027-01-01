//! Focus / Blocking Engine: FocusSignal-ı Study Mode qaydalarına görə qiymətləndirir,
//! BlockDecision-u Tauri "block-decision" event-i kimi göndərir.
//! Yalnız yumşaq bloklama: qərar verilir, overlay-i başqa modul göstərir.

use std::future::Future;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use shared_types::{BlockDecision, FocusSignal};
use sqlx::SqlitePool;
use tauri::Emitter;
use tokio::sync::mpsc::Receiver;
use tokio::time::sleep;
use tracing::{error, info, warn};

/// Bir proses üçün son 24 saatda verilə bilən maksimum əlavə vaxt sayı.
const MAX_GRANTS_PER_24H: u32 = 3;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;
const RETRY_DELAYS_MS: [u64; 3] = [100, 300, 1000];

const CREATE_CONFIG_SQL: &str = "CREATE TABLE IF NOT EXISTS study_mode_config (
    id INTEGER PRIMARY KEY,
    is_active INTEGER NOT NULL,
    blocked_processes TEXT NOT NULL,
    daily_time_limit_minutes INTEGER
)";

const CREATE_GRANTS_SQL: &str = "CREATE TABLE IF NOT EXISTS extra_time_grants (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    process_name TEXT NOT NULL,
    granted_at INTEGER NOT NULL,
    minutes INTEGER NOT NULL
)";

/// study_mode_config sətrinin işlənmiş forması.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub is_active: bool,
    pub blocked_processes: Vec<String>,
    /// MVP v0: OXUNUR, amma qərar məntiqində İSTİFADƏ OLUNMUR.
    pub daily_time_limit_minutes: Option<i64>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            is_active: false,
            blocked_processes: Vec::new(),
            daily_time_limit_minutes: None,
        }
    }
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Saf məntiq (Tauri və DB yoxdur)
// ---------------------------------------------------------------------------

/// Proses blok siyahısındadırmı (böyük/kiçik hərfə həssas deyil).
pub fn is_blocked_process(config: &Config, process_name: &str) -> bool {
    let name = process_name.trim().to_lowercase();
    config
        .blocked_processes
        .iter()
        .any(|p| p.trim().to_lowercase() == name)
}

/// Qərar funksiyası.
/// `active_grant`: bu proses üçün hazırda aktiv əlavə vaxt var.
/// `grants_last_24h`: bu proses üçün son 24 saatda verilmiş əlavə vaxt sayı.
///
/// NOTE: `config.daily_time_limit_minutes` MVP v0-da qərar məntiqində istifadə olunmur.
pub fn evaluate(
    config: &Config,
    active_grant: bool,
    grants_last_24h: u32,
    signal: &FocusSignal,
) -> BlockDecision {
    let process_name = signal.process_name.clone();

    if !config.is_active {
        return BlockDecision {
            should_block: false,
            reason: "Study Mode söndürülüb".to_string(),
            process_name,
            can_request_extra_time: false,
        };
    }

    if is_blocked_process(config, &signal.process_name) {
        if active_grant {
            return BlockDecision {
                should_block: false,
                reason: "Əlavə vaxt aktivdir".to_string(),
                process_name,
                can_request_extra_time: false,
            };
        }
        return BlockDecision {
            should_block: true,
            reason: format!("{} Study Mode zamanı bloklanıb", signal.process_name),
            process_name,
            can_request_extra_time: grants_last_24h < MAX_GRANTS_PER_24H,
        };
    }

    BlockDecision {
        should_block: false,
        reason: "Bloklanmayıb".to_string(),
        process_name,
        can_request_extra_time: false,
    }
}

/// JSON array string -> siyahı. Xəta olarsa warn və boş siyahı.
pub fn parse_blocked_processes(raw: &str) -> Vec<String> {
    match serde_json::from_str::<Vec<String>>(raw) {
        Ok(list) => list,
        Err(e) => {
            warn!("focus_engine: blocked_processes JSON parse failed ({e}), treating as empty");
            Vec::new()
        }
    }
}

// ---------------------------------------------------------------------------
// DB qatı
// ---------------------------------------------------------------------------

async fn init_db(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    sqlx::query(CREATE_CONFIG_SQL).execute(pool).await?;
    sqlx::query(CREATE_GRANTS_SQL).execute(pool).await?;
    // Cədvəl boşdursa default sətir.
    sqlx::query(
        "INSERT INTO study_mode_config (id, is_active, blocked_processes, daily_time_limit_minutes) \
         SELECT 1, 0, '[]', NULL \
         WHERE NOT EXISTS (SELECT 1 FROM study_mode_config)",
    )
    .execute(pool)
    .await?;
    Ok(())
}

async fn load_config(pool: &SqlitePool) -> Result<Config, sqlx::Error> {
    let row = sqlx::query_as::<_, (i64, String, Option<i64>)>(
        "SELECT is_active, blocked_processes, daily_time_limit_minutes \
         FROM study_mode_config ORDER BY id LIMIT 1",
    )
    .fetch_optional(pool)
    .await?;

    Ok(match row {
        Some((is_active, raw, limit)) => Config {
            is_active: is_active != 0,
            blocked_processes: parse_blocked_processes(&raw),
            daily_time_limit_minutes: limit,
        },
        None => Config::default(),
    })
}

/// (aktiv əlavə vaxt var?, son 24 saatda say)
async fn load_grants(
    pool: &SqlitePool,
    process_name: &str,
    now: i64,
) -> Result<(bool, u32), sqlx::Error> {
    let since = now.saturating_sub(DAY_MS);
    let rows = sqlx::query_as::<_, (i64, i64)>(
        "SELECT granted_at, minutes FROM extra_time_grants \
         WHERE LOWER(process_name) = LOWER(?1) AND granted_at > ?2",
    )
    .bind(process_name.trim())
    .bind(since)
    .fetch_all(pool)
    .await?;

    let active = rows
        .iter()
        .any(|(granted_at, minutes)| granted_at.saturating_add(minutes.saturating_mul(60_000)) > now);
    let count = u32::try_from(rows.len()).unwrap_or(u32::MAX);
    Ok((active, count))
}

/// Bir siqnal üçün tam qərar: config oxu -> (lazımdırsa) grant oxu -> evaluate.
/// DB oxuma xətasında yumşaq bloklama prinsipi ilə bloklamır (fail-open).
async fn decide(pool: &SqlitePool, signal: &FocusSignal, now: i64) -> BlockDecision {
    let config = match load_config(pool).await {
        Ok(c) => c,
        Err(e) => {
            error!("focus_engine: failed to read study_mode_config: {e}");
            return fail_open(signal);
        }
    };

    let (active_grant, grants) =
        if config.is_active && is_blocked_process(&config, &signal.process_name) {
            match load_grants(pool, &signal.process_name, now).await {
                Ok(v) => v,
                Err(e) => {
                    error!("focus_engine: failed to read extra_time_grants: {e}");
                    return fail_open(signal);
                }
            }
        } else {
            (false, 0)
        };

    evaluate(&config, active_grant, grants, signal)
}

fn fail_open(signal: &FocusSignal) -> BlockDecision {
    BlockDecision {
        should_block: false,
        reason: "Konfiqurasiya oxuna bilmədi".to_string(),
        process_name: signal.process_name.clone(),
        can_request_extra_time: false,
    }
}

/// İlk cəhd + xəta olarsa 100ms, 300ms, 1000ms gözləyib təkrar.
async fn retry_db<T, F, Fut>(label: &str, mut op: F) -> Result<T, sqlx::Error>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, sqlx::Error>>,
{
    let mut last_err = match op().await {
        Ok(v) => return Ok(v),
        Err(e) => e,
    };
    for delay in RETRY_DELAYS_MS {
        warn!("focus_engine: {label} failed ({last_err}), retrying in {delay}ms");
        sleep(Duration::from_millis(delay)).await;
        match op().await {
            Ok(v) => return Ok(v),
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Modulun giriş nöqtəsi. `rx` bağlananda təmiz bitir.
pub async fn run(rx: Receiver<FocusSignal>, pool: SqlitePool, app: tauri::AppHandle) {
    run_with(rx, pool, move |decision: &BlockDecision| {
        if let Err(e) = app.emit("block-decision", decision) {
            warn!("focus_engine: emit failed: {e}");
        }
    })
    .await;
}

/// Əlavə vaxt tələbi. `Ok(true)` yazıldı, `Ok(false)` limit dolub (son 24 saatda 3),
/// `Err` yanlış arqument və ya DB xətası.
pub async fn request_extra_time(
    pool: &SqlitePool,
    process_name: &str,
    minutes: u32,
) -> Result<bool, String> {
    request_extra_time_at(pool, process_name, minutes, now_millis()).await
}

// ---------------------------------------------------------------------------
// Daxili: test edilə bilən variantlar
// ---------------------------------------------------------------------------

/// `run`-ın Tauri-dən asılı olmayan gövdəsi (emit funksiya kimi verilir).
async fn run_with<F>(mut rx: Receiver<FocusSignal>, pool: SqlitePool, emit: F)
where
    F: Fn(&BlockDecision),
{
    info!("focus_engine started");

    if let Err(e) = retry_db("init", || init_db(&pool)).await {
        error!("focus_engine: DB init failed, continuing anyway: {e}");
    }

    // Hər siqnalda config yenidən oxunur (decide daxilində).
    while let Some(signal) = rx.recv().await {
        let decision = decide(&pool, &signal, now_millis()).await;
        emit(&decision);
    }

    warn!("focus_engine: input channel closed, stopping");
}

async fn request_extra_time_at(
    pool: &SqlitePool,
    process_name: &str,
    minutes: u32,
    now: i64,
) -> Result<bool, String> {
    if !(1..=10).contains(&minutes) {
        return Err(format!(
            "minutes 1 ilə 10 arasında olmalıdır, verilən: {minutes}"
        ));
    }
    let name = process_name.trim();
    if name.is_empty() {
        return Err("process_name boş ola bilməz".to_string());
    }

    let since = now.saturating_sub(DAY_MS);

    let inserted = retry_db("extra time insert", || async {
        sqlx::query(CREATE_GRANTS_SQL).execute(pool).await?;
        // Say yoxlaması və INSERT tək atomik əmrdir (yarış vəziyyəti yoxdur).
        let res = sqlx::query(
            "INSERT INTO extra_time_grants (process_name, granted_at, minutes) \
             SELECT ?1, ?2, ?3 \
             WHERE (SELECT COUNT(*) FROM extra_time_grants \
                    WHERE LOWER(process_name) = LOWER(?4) AND granted_at > ?5) < 3",
        )
        .bind(name)
        .bind(now)
        .bind(i64::from(minutes))
        .bind(name)
        .bind(since)
        .execute(pool)
        .await?;
        Ok(res.rows_affected() == 1)
    })
    .await
    .map_err(|e| format!("DB xətası: {e}"))?;

    Ok(inserted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;
    use std::sync::{Arc, Mutex};
    use tokio::sync::mpsc;

    const NOW: i64 = 1_700_000_000_000;

    fn sig(p: &str) -> FocusSignal {
        FocusSignal {
            timestamp: NOW,
            process_name: p.to_string(),
            window_title: "t".to_string(),
        }
    }

    fn cfg(active: bool, list: &[&str]) -> Config {
        Config {
            is_active: active,
            blocked_processes: list.iter().map(|s| s.to_string()).collect(),
            daily_time_limit_minutes: Some(60),
        }
    }

    async fn test_pool() -> SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("memory db");
        init_db(&pool).await.expect("init");
        pool
    }

    // ---- saf funksiya ----

    #[test]
    fn inactive_never_blocks() {
        let d = evaluate(&cfg(false, &["chrome.exe"]), false, 0, &sig("chrome.exe"));
        assert!(!d.should_block);
        assert_eq!(d.reason, "Study Mode söndürülüb");
        assert!(!d.can_request_extra_time);
    }

    #[test]
    fn blocked_process_is_blocked() {
        let d = evaluate(&cfg(true, &["chrome.exe"]), false, 0, &sig("chrome.exe"));
        assert!(d.should_block);
        assert_eq!(d.reason, "chrome.exe Study Mode zamanı bloklanıb");
        assert_eq!(d.process_name, "chrome.exe");
        assert!(d.can_request_extra_time);
    }

    #[test]
    fn matching_is_case_insensitive() {
        let d = evaluate(&cfg(true, &["Chrome.EXE"]), false, 0, &sig("chrome.exe"));
        assert!(d.should_block);
        let d = evaluate(&cfg(true, &["chrome.exe"]), false, 0, &sig("CHROME.EXE"));
        assert!(d.should_block);
    }

    #[test]
    fn active_grant_allows() {
        let d = evaluate(&cfg(true, &["chrome.exe"]), true, 1, &sig("chrome.exe"));
        assert!(!d.should_block);
        assert_eq!(d.reason, "Əlavə vaxt aktivdir");
    }

    #[test]
    fn extra_time_limit_is_three() {
        let c = cfg(true, &["chrome.exe"]);
        assert!(evaluate(&c, false, 2, &sig("chrome.exe")).can_request_extra_time);
        assert!(!evaluate(&c, false, 3, &sig("chrome.exe")).can_request_extra_time);
        assert!(!evaluate(&c, false, 7, &sig("chrome.exe")).can_request_extra_time);
    }

    #[test]
    fn not_in_list_is_not_blocked() {
        let d = evaluate(&cfg(true, &["chrome.exe"]), false, 0, &sig("code.exe"));
        assert!(!d.should_block);
        assert_eq!(d.reason, "Bloklanmayıb");
        assert!(!d.can_request_extra_time);
    }

    #[test]
    fn daily_limit_does_not_affect_decision() {
        let mut c = cfg(true, &["chrome.exe"]);
        c.daily_time_limit_minutes = None;
        let a = evaluate(&c, false, 0, &sig("chrome.exe"));
        c.daily_time_limit_minutes = Some(1);
        let b = evaluate(&c, false, 0, &sig("chrome.exe"));
        assert_eq!(a.should_block, b.should_block);
        assert_eq!(a.reason, b.reason);
    }

    #[test]
    fn invalid_json_gives_empty_list() {
        assert!(parse_blocked_processes("not json").is_empty());
        assert!(parse_blocked_processes("{\"a\":1}").is_empty());
        assert_eq!(parse_blocked_processes("[\"a.exe\"]"), vec!["a.exe".to_string()]);
    }

    // ---- DB ----

    #[tokio::test]
    async fn init_inserts_default_row_once() {
        let pool = test_pool().await;
        init_db(&pool).await.expect("second init");
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM study_mode_config")
            .fetch_one(&pool)
            .await
            .expect("count");
        assert_eq!(n, 1);
        let c = load_config(&pool).await.expect("load");
        assert!(!c.is_active);
        assert!(c.blocked_processes.is_empty());
        assert_eq!(c.daily_time_limit_minutes, None);
    }

    #[tokio::test]
    async fn invalid_json_in_db_means_no_blocking() {
        let pool = test_pool().await;
        sqlx::query("UPDATE study_mode_config SET is_active = 1, blocked_processes = 'oops' WHERE id = 1")
            .execute(&pool)
            .await
            .expect("update");
        let d = decide(&pool, &sig("chrome.exe"), NOW).await;
        assert!(!d.should_block);
        assert_eq!(d.reason, "Bloklanmayıb");
    }

    #[tokio::test]
    async fn extra_time_validation_and_limit() {
        let pool = test_pool().await;
        assert!(request_extra_time_at(&pool, "chrome.exe", 0, NOW).await.is_err());
        assert!(request_extra_time_at(&pool, "chrome.exe", 11, NOW).await.is_err());

        for i in 0..3 {
            let r = request_extra_time_at(&pool, "chrome.exe", 5, NOW + i).await;
            assert_eq!(r, Ok(true));
        }
        assert_eq!(request_extra_time_at(&pool, "chrome.exe", 5, NOW + 10).await, Ok(false));
        // case-insensitive say
        assert_eq!(request_extra_time_at(&pool, "CHROME.EXE", 5, NOW + 11).await, Ok(false));
        // başqa proses ayrıca sayılır
        assert_eq!(request_extra_time_at(&pool, "steam.exe", 5, NOW + 12).await, Ok(true));
        // 24 saat keçəndən sonra yenidən mümkündür
        assert_eq!(
            request_extra_time_at(&pool, "chrome.exe", 5, NOW + DAY_MS + 100).await,
            Ok(true)
        );
    }

    #[tokio::test]
    async fn grant_activates_and_expires() {
        let pool = test_pool().await;
        sqlx::query("UPDATE study_mode_config SET is_active = 1, blocked_processes = '[\"chrome.exe\"]' WHERE id = 1")
            .execute(&pool)
            .await
            .expect("update");

        let d = decide(&pool, &sig("chrome.exe"), NOW).await;
        assert!(d.should_block && d.can_request_extra_time);

        assert_eq!(request_extra_time_at(&pool, "chrome.exe", 5, NOW).await, Ok(true));

        // 4 dəqiqə sonra aktivdir
        let d = decide(&pool, &sig("chrome.exe"), NOW + 4 * 60_000).await;
        assert!(!d.should_block);
        assert_eq!(d.reason, "Əlavə vaxt aktivdir");

        // 5 dəqiqə sonra bitib, yenə bloklanır, 1 grant istifadə olunub
        let d = decide(&pool, &sig("chrome.exe"), NOW + 5 * 60_000).await;
        assert!(d.should_block);
        assert!(d.can_request_extra_time);
    }

    #[tokio::test]
    async fn run_loop_reads_config_on_every_signal() {
        let pool = test_pool().await;
        let (tx, rx) = mpsc::channel(8);
        let out: Arc<Mutex<Vec<BlockDecision>>> = Arc::new(Mutex::new(Vec::new()));
        let out2 = Arc::clone(&out);

        let handle = tokio::spawn(run_with(rx, pool.clone(), move |d: &BlockDecision| {
            if let Ok(mut v) = out2.lock() {
                v.push(d.clone());
            }
        }));

        async fn wait_len(out: &Arc<Mutex<Vec<BlockDecision>>>, n: usize) {
            for _ in 0..100 {
                if out.lock().map(|v| v.len()).unwrap_or(0) >= n {
                    return;
                }
                sleep(Duration::from_millis(10)).await;
            }
        }

        tx.send(sig("chrome.exe")).await.expect("send");
        wait_len(&out, 1).await;

        sqlx::query("UPDATE study_mode_config SET is_active = 1, blocked_processes = '[\"chrome.exe\"]' WHERE id = 1")
            .execute(&pool)
            .await
            .expect("update");
        tx.send(sig("chrome.exe")).await.expect("send");
        wait_len(&out, 2).await;

        sqlx::query("UPDATE study_mode_config SET is_active = 0 WHERE id = 1")
            .execute(&pool)
            .await
            .expect("update");
        tx.send(sig("chrome.exe")).await.expect("send");
        wait_len(&out, 3).await;

        drop(tx);
        let _ = handle.await;

        let v = out.lock().expect("lock");
        assert_eq!(v.len(), 3);
        assert!(!v[0].should_block);
        assert!(v[1].should_block);
        assert!(!v[2].should_block);
        assert_eq!(v[2].reason, "Study Mode söndürülüb");
    }
}
