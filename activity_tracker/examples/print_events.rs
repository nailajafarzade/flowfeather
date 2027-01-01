use std::time::Duration;

#[tokio::main]
async fn main() {
    let (tx, mut rx) = tokio::sync::mpsc::channel(64);
    let handle = tokio::spawn(activity_tracker::run(tx));

    println!("60 saniyə hadisələr izlənir. Pəncərə dəyişin, 60+ san. gözləyin...");

    let deadline = tokio::time::sleep(Duration::from_secs(60));
    tokio::pin!(deadline);

    loop {
        tokio::select! {
            _ = &mut deadline => break,
            ev = rx.recv() => match ev {
                Some(e) => println!(
                    "[{}] {} | \"{}\" | idle={} ({} ms)",
                    e.timestamp, e.process_name, e.window_title, e.is_idle, e.idle_duration_ms
                ),
                None => break,
            }
        }
    }

    // Qəbuledicini bağlayırıq; run() növbəti tick-də təmiz bitir.
    drop(rx);
    let _ = handle.await;
    println!("Bitdi.");
}
