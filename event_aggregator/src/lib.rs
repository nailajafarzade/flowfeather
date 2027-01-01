//! Event Aggregator: ActivityEvent-ləri qəbul edir.
//! - Fast path: hər hadisə dərhal FocusSignal-a çevrilib `focus_tx`-ə göndərilir.
//! - Slow path: hadisələr ayrı Tokio task-da toplanır və SQLite-a TƏK transaction ilə yazılır.

use std::future::Future;
use std::time::Duration;

use shared_types::{ActivityEvent, FocusSignal};
use sqlx::SqlitePool;
use tokio::sync::mpsc::{self, error::TrySendError, Receiver, Sender, UnboundedReceiver};
use tokio::time::{interval_at, sleep, Instant as TokioInstant, MissedTickBehavior};
use tracing::{error, info, warn};

/// Bufer bu qədər hadisəyə çatanda flush olunur.
pub const BATCH_SIZE: usize = 100;
/// Bufer ən geci bu intervalda flush olunur.
pub const FLUSH_INTERVAL_MS: u64 = 2000;
/// DB yazma xətasında ardıcıl gözləmələr (ms).
const RETRY_DELAYS_MS: [u64; 3] = [100, 300, 1000];

const CREATE_TABLE_SQL: &str = "CREATE TABLE IF NOT EXISTS activity_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    timestamp INTEGER NOT NULL,
    process_name TEXT NOT NULL,
    window_title TEXT NOT NULL,
    is_idle INTEGER NOT NULL,
    idle_duration_ms INTEGER
)";

const INSERT_SQL: &str = "INSERT INTO activity_log \
    (timestamp, process_name, window_title, is_idle, idle_duration_ms) \
    VALUES (?1, ?2, ?3, ?4, ?5)";

/// Modulun giriş nöqtəsi.
pub async fn run(
    mut rx: Receiver<ActivityEvent>,
    pool: SqlitePool,
    focus_tx: Sender<FocusSignal>,
) {
    info!("event_aggregator started");

    if let Err(e) = retry_db("init", || init_db(&pool)).await {
        error!("event_aggregator: DB init failed, continuing anyway: {e}");
    }

    // Slow path: yazma ayrı task-dadır. Unbounded kanal fast path-ı heç vaxt bloklamır
    // (hadisələr yalnız dəyişiklikdə gəldiyi üçün həcm kiçikdir).
    let (writer_tx, writer_rx) = mpsc::unbounded_channel::<ActivityEvent>();
    let writer = tokio::spawn(writer_task(pool.clone(), writer_rx));

    let mut focus_open = true;

    loop {
        let Some(event) = rx.recv().await else {
            warn!("event_aggregator: input channel closed, flushing and stopping");
            break;
        };

        // Fast path: gözləmə yoxdur, DB yoxdur.
        if focus_open {
            let signal = FocusSignal {
                timestamp: event.timestamp,
                process_name: event.process_name.clone(),
                window_title: event.window_title.clone(),
            };
            match focus_tx.try_send(signal) {
                Ok(()) => {}
                Err(TrySendError::Full(_)) => {
                    warn!("event_aggregator: focus channel full, signal dropped");
                }
                Err(TrySendError::Closed(_)) => {
                    warn!("event_aggregator: focus channel closed, continuing with DB writes only");
                    focus_open = false;
                }
            }
        }

        // Slow path-a ötür.
        if writer_tx.send(event).is_err() {
            error!("event_aggregator: writer task stopped unexpectedly");
            break;
        }
    }

    // Writer kanalı bağlanır: writer qalan buferi flush edib bitir.
    drop(writer_tx);
    if let Err(e) = writer.await {
        error!("event_aggregator: writer task failed: {e}");
    }
    info!("event_aggregator stopped");
}

/// Cədvəl və PRAGMA-lar.
async fn init_db(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    // Hamısı eyni bağlantıda icra olunur.
    // Qeyd: journal_mode=WAL bazaya yazılır (qalıcıdır), synchronous isə yalnız BU bağlantıya aiddir.
    // Pool-un digər bağlantıları üçün synchronous pool yaradılanda (connect options) verilməlidir.
    let mut conn = pool.acquire().await?;
    sqlx::query(CREATE_TABLE_SQL).execute(&mut *conn).await?;
    sqlx::query("PRAGMA journal_mode = WAL").execute(&mut *conn).await?;
    sqlx::query("PRAGMA synchronous = NORMAL").execute(&mut *conn).await?;
    Ok(())
}

/// Bufer toplayan və flush edən task.
async fn writer_task(pool: SqlitePool, mut rx: UnboundedReceiver<ActivityEvent>) {
    let mut buf: Vec<ActivityEvent> = Vec::with_capacity(BATCH_SIZE);
    let period = Duration::from_millis(FLUSH_INTERVAL_MS);
    let mut ticker = interval_at(TokioInstant::now() + period, period);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);

    loop {
        tokio::select! {
            maybe = rx.recv() => match maybe {
                Some(ev) => {
                    buf.push(ev);
                    if buf.len() >= BATCH_SIZE {
                        flush(&pool, &mut buf).await;
                    }
                }
                None => {
                    flush(&pool, &mut buf).await;
                    return;
                }
            },
            _ = ticker.tick() => {
                if !buf.is_empty() {
                    flush(&pool, &mut buf).await;
                }
            }
        }
    }
}

/// Buferi yazır. Uğurlu da olsa, uğursuz da olsa (3 retry-dan sonra) bufer təmizlənir.
async fn flush(pool: &SqlitePool, buf: &mut Vec<ActivityEvent>) {
    if buf.is_empty() {
        return;
    }
    let count = buf.len();
    match retry_db("batch insert", || insert_batch(pool, buf)).await {
        Ok(()) => info!("event_aggregator: flushed {count} events"),
        Err(e) => error!("event_aggregator: batch of {count} events dropped: {e}"),
    }
    buf.clear();
}

/// Tək transaction, hər sətir üçün bind ilə INSERT.
async fn insert_batch(pool: &SqlitePool, batch: &[ActivityEvent]) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    for ev in batch {
        let idle_ms = i64::try_from(ev.idle_duration_ms).unwrap_or(i64::MAX);
        sqlx::query(INSERT_SQL)
            .bind(ev.timestamp)
            .bind(&ev.process_name)
            .bind(&ev.window_title)
            .bind(i64::from(ev.is_idle))
            .bind(idle_ms)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await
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
        warn!("event_aggregator: {label} failed ({last_err}), retrying in {delay}ms");
        sleep(Duration::from_millis(delay)).await;
        match op().await {
            Ok(v) => return Ok(v),
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;
    use std::time::Instant;
    use tokio::time::timeout;

    async fn test_pool() -> SqlitePool {
        SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("memory db")
    }

    fn ev(i: i64) -> ActivityEvent {
        let idle = i % 2 == 0;
        ActivityEvent {
            timestamp: i,
            process_name: format!("p{i}.exe"),
            window_title: format!("t{i}"),
            is_idle: idle,
            idle_duration_ms: if idle { (i as u64) * 10 } else { 0 },
        }
    }

    async fn count(pool: &SqlitePool) -> i64 {
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM activity_log")
            .fetch_one(pool)
            .await
            .expect("count")
    }

    #[tokio::test]
    async fn events_are_written_correctly() {
        let pool = test_pool().await;
        let (tx, rx) = mpsc::channel(16);
        let (ftx, _frx) = mpsc::channel(16);

        for i in 1..=3 {
            tx.send(ev(i)).await.expect("send");
        }
        drop(tx);
        run(rx, pool.clone(), ftx).await;

        let rows = sqlx::query_as::<_, (i64, String, String, i64, Option<i64>)>(
            "SELECT timestamp, process_name, window_title, is_idle, idle_duration_ms \
             FROM activity_log ORDER BY id",
        )
        .fetch_all(&pool)
        .await
        .expect("select");

        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0], (1, "p1.exe".into(), "t1".into(), 0, Some(0)));
        assert_eq!(rows[1], (2, "p2.exe".into(), "t2".into(), 1, Some(20)));
        assert_eq!(rows[2], (3, "p3.exe".into(), "t3".into(), 0, Some(0)));
    }

    #[tokio::test]
    async fn fast_path_does_not_wait_for_db_flush() {
        let pool = test_pool().await;
        let (tx, rx) = mpsc::channel(16);
        let (ftx, mut frx) = mpsc::channel(16);
        let handle = tokio::spawn(run(rx, pool.clone(), ftx));

        let start = Instant::now();
        tx.send(ev(7)).await.expect("send");
        let sig = timeout(Duration::from_millis(500), frx.recv())
            .await
            .expect("signal timeout")
            .expect("signal");
        let elapsed = start.elapsed();

        assert_eq!(sig.timestamp, 7);
        assert_eq!(sig.process_name, "p7.exe");
        assert_eq!(sig.window_title, "t7");
        assert!(elapsed < Duration::from_millis(500), "too slow: {elapsed:?}");
        // Signal gəldi, amma flush (2s) hələ olmayıb.
        assert_eq!(count(&pool).await, 0);

        drop(tx);
        let _ = handle.await;
        assert_eq!(count(&pool).await, 1);
    }

    #[tokio::test]
    async fn hundred_events_force_flush() {
        let pool = test_pool().await;
        let (tx, rx) = mpsc::channel(256);
        let (ftx, _frx) = mpsc::channel(256);
        let handle = tokio::spawn(run(rx, pool.clone(), ftx));

        for i in 0..99 {
            tx.send(ev(i)).await.expect("send");
        }
        sleep(Duration::from_millis(300)).await;
        assert_eq!(count(&pool).await, 0, "99 events must not flush yet");

        tx.send(ev(99)).await.expect("send");
        let mut flushed = false;
        for _ in 0..50 {
            sleep(Duration::from_millis(20)).await;
            if count(&pool).await == 100 {
                flushed = true;
                break;
            }
        }
        assert!(flushed, "100th event must trigger flush before the 2s timer");

        drop(tx);
        let _ = handle.await;
    }

    #[tokio::test]
    async fn remaining_events_flushed_on_close() {
        let pool = test_pool().await;
        let (tx, rx) = mpsc::channel(16);
        let (ftx, _frx) = mpsc::channel(16);

        for i in 0..5 {
            tx.send(ev(i)).await.expect("send");
        }
        drop(tx);

        timeout(Duration::from_secs(1), run(rx, pool.clone(), ftx))
            .await
            .expect("run must finish promptly");
        assert_eq!(count(&pool).await, 5);
    }

    #[tokio::test]
    async fn db_writes_continue_when_focus_channel_closed() {
        let pool = test_pool().await;
        let (tx, rx) = mpsc::channel(16);
        let (ftx, frx) = mpsc::channel(16);
        drop(frx);

        for i in 0..3 {
            tx.send(ev(i)).await.expect("send");
        }
        drop(tx);
        run(rx, pool.clone(), ftx).await;

        assert_eq!(count(&pool).await, 3);
    }
}
