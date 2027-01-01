//! Windows API çağırmayan saf məntiq. Testlər üçün asandır.

use shared_types::ActivityEvent;

use crate::IDLE_THRESHOLD_MS;

/// Hazırkı an haqqında məlumat.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub timestamp: i64,
    pub process_name: String,
    pub window_title: String,
    pub idle_ms: u64,
}

impl Snapshot {
    pub fn is_idle(&self) -> bool {
        self.idle_ms > IDLE_THRESHOLD_MS
    }
}

/// Sonuncu göndərilmiş/müşahidə olunmuş vəziyyət.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    pub process_name: String,
    pub window_title: String,
    pub is_idle: bool,
}

impl State {
    pub fn from_snapshot(s: &Snapshot) -> State {
        State {
            process_name: s.process_name.clone(),
            window_title: s.window_title.clone(),
            is_idle: s.is_idle(),
        }
    }
}

/// GetTickCount (u32) dəyərlərindən idle müddəti; u32 wrap-ı düzgün idarə edir.
pub fn idle_ms_from_ticks(now_tick: u32, last_input_tick: u32) -> u64 {
    now_tick.wrapping_sub(last_input_tick) as u64
}

/// Event göndərilməlidirsə qaytarır.
/// - `prev == None`: ilkin event.
/// - process_name və ya window_title dəyişəndə.
/// - is_idle dəyişəndə.
pub fn next_event(prev: Option<&State>, now: &Snapshot) -> Option<ActivityEvent> {
    let now_idle = now.is_idle();

    let changed = match prev {
        None => true,
        Some(p) => {
            p.process_name != now.process_name
                || p.window_title != now.window_title
                || p.is_idle != now_idle
        }
    };

    if !changed {
        return None;
    }

    Some(ActivityEvent {
        timestamp: now.timestamp,
        process_name: now.process_name.clone(),
        window_title: now.window_title.clone(),
        is_idle: now_idle,
        idle_duration_ms: if now_idle { now.idle_ms } else { 0 },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(proc_: &str, title: &str, idle_ms: u64, ts: i64) -> Snapshot {
        Snapshot {
            timestamp: ts,
            process_name: proc_.to_string(),
            window_title: title.to_string(),
            idle_ms,
        }
    }

    #[test]
    fn initial_event_is_sent() {
        let s = snap("chrome.exe", "YouTube - Google Chrome", 0, 1);
        let ev = next_event(None, &s);
        let ev = ev.expect("initial event expected");
        assert_eq!(ev.process_name, "chrome.exe");
        assert!(!ev.is_idle);
        assert_eq!(ev.idle_duration_ms, 0);
        assert_eq!(ev.timestamp, 1);
    }

    #[test]
    fn no_change_no_event() {
        let s1 = snap("code.exe", "main.rs", 100, 1);
        let prev = State::from_snapshot(&s1);
        let s2 = snap("code.exe", "main.rs", 5000, 2);
        assert!(next_event(Some(&prev), &s2).is_none());
    }

    #[test]
    fn title_change_sends_event() {
        let prev = State::from_snapshot(&snap("chrome.exe", "Tab A", 0, 1));
        let ev = next_event(Some(&prev), &snap("chrome.exe", "Tab B", 0, 2));
        assert_eq!(ev.map(|e| e.window_title), Some("Tab B".to_string()));
    }

    #[test]
    fn process_change_sends_event() {
        let prev = State::from_snapshot(&snap("chrome.exe", "X", 0, 1));
        let ev = next_event(Some(&prev), &snap("code.exe", "X", 0, 2));
        assert_eq!(ev.map(|e| e.process_name), Some("code.exe".to_string()));
    }

    #[test]
    fn becoming_idle_sends_event_with_duration() {
        let prev = State::from_snapshot(&snap("a.exe", "t", 59_000, 1));
        let ev = next_event(Some(&prev), &snap("a.exe", "t", 61_000, 2));
        let ev = ev.expect("idle transition expected");
        assert!(ev.is_idle);
        assert_eq!(ev.idle_duration_ms, 61_000);
    }

    #[test]
    fn returning_from_idle_sends_event_with_zero_duration() {
        let prev = State::from_snapshot(&snap("a.exe", "t", 120_000, 1));
        let ev = next_event(Some(&prev), &snap("a.exe", "t", 200, 2));
        let ev = ev.expect("active transition expected");
        assert!(!ev.is_idle);
        assert_eq!(ev.idle_duration_ms, 0);
    }

    #[test]
    fn staying_idle_sends_nothing() {
        let prev = State::from_snapshot(&snap("a.exe", "t", 61_000, 1));
        assert!(next_event(Some(&prev), &snap("a.exe", "t", 90_000, 2)).is_none());
    }

    #[test]
    fn idle_threshold_boundary() {
        // Tam 60000 idle sayılmır, "çox" olmalıdır.
        assert!(!snap("a", "b", 60_000, 0).is_idle());
        assert!(snap("a", "b", 60_001, 0).is_idle());
    }

    #[test]
    fn tick_wraparound() {
        assert_eq!(idle_ms_from_ticks(1000, 400), 600);
        // now sayğac dövrə qayıdıb, last_input dövrədən əvvəl idi
        assert_eq!(idle_ms_from_ticks(5, u32::MAX - 9), 15);
        assert_eq!(idle_ms_from_ticks(0, 0), 0);
    }
}
