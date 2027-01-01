use std::collections::HashMap;

use crate::models::{ActivityEntry, ActivityRow, ActivitySummary};

const MAX_ROW_DURATION_MS: i64 = 300_000;

fn ms_to_rounded_minutes(ms: i64) -> i64 {
    (ms as f64 / 60_000.0).round() as i64
}

pub(crate) fn compute_summary(rows: &[ActivityRow], to: i64, now: i64) -> ActivitySummary {
    if rows.is_empty() {
        return ActivitySummary {
            total_active_minutes: 0,
            entries: Vec::new(),
        };
    }

    let range_end = now.min(to);
    let mut process_durations_ms: HashMap<&str, i64> = HashMap::new();
    let mut total_active_ms: i64 = 0;

    for (idx, row) in rows.iter().enumerate() {
        if row.is_idle == 1 {
            continue;
        }

        let next_ts = match rows.get(idx + 1) {
            Some(next_row) => next_row.timestamp,
            None => range_end,
        };

        let raw_duration = (next_ts - row.timestamp).max(0);
        let capped_duration = raw_duration.min(MAX_ROW_DURATION_MS);

        if capped_duration == 0 {
            continue;
        }

        total_active_ms += capped_duration;
        *process_durations_ms
            .entry(row.process_name.as_str())
            .or_insert(0) += capped_duration;
    }

    let mut grouped: Vec<(String, i64, i64)> = process_durations_ms
        .into_iter()
        .filter_map(|(name, ms)| {
            let minutes = ms_to_rounded_minutes(ms);
            if minutes > 0 {
                Some((name.to_string(), minutes, ms))
            } else {
                None
            }
        })
        .collect();

    grouped.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| b.2.cmp(&a.2))
            .then_with(|| a.0.cmp(&b.0))
    });

    let entries = grouped
        .into_iter()
        .map(|(process_name, duration_minutes, _)| ActivityEntry {
            process_name,
            duration_minutes,
        })
        .collect();

    ActivitySummary {
        total_active_minutes: ms_to_rounded_minutes(total_active_ms),
        entries,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(timestamp: i64, process_name: &str, is_idle: i64) -> ActivityRow {
        ActivityRow {
            timestamp,
            process_name: process_name.to_string(),
            is_idle,
        }
    }

    #[test]
    fn empty_rows_returns_zero_summary() {
        let summary = compute_summary(&[], 1_000_000, 1_000_000);
        assert_eq!(summary.total_active_minutes, 0);
        assert!(summary.entries.is_empty());
    }

    #[test]
    fn caps_single_row_duration_at_five_minutes() {
        let rows = vec![
            row(0, "code.exe", 0),
            row(900_000, "chrome.exe", 0),
        ];
        let summary = compute_summary(&rows, 1_020_000, 1_020_000);

        assert_eq!(summary.total_active_minutes, 7);
        assert_eq!(
            summary.entries,
            vec![
                ActivityEntry {
                    process_name: "code.exe".to_string(),
                    duration_minutes: 5,
                },
                ActivityEntry {
                    process_name: "chrome.exe".to_string(),
                    duration_minutes: 2,
                },
            ]
        );
    }

    #[test]
    fn excludes_idle_rows_while_capping_previous_active_row() {
        let rows = vec![
            row(0, "code.exe", 0),
            row(120_000, "code.exe", 1),
            row(600_000, "chrome.exe", 0),
        ];
        let summary = compute_summary(&rows, 780_000, 780_000);

        assert_eq!(summary.total_active_minutes, 5);
        assert_eq!(
            summary.entries,
            vec![
                ActivityEntry {
                    process_name: "chrome.exe".to_string(),
                    duration_minutes: 3,
                },
                ActivityEntry {
                    process_name: "code.exe".to_string(),
                    duration_minutes: 2,
                },
            ]
        );
    }

    #[test]
    fn groups_by_process_sorts_descending_and_rounds_correctly() {
        let rows = vec![
            row(0, "chrome.exe", 0),
            row(40_000, "slack.exe", 0),
            row(60_000, "chrome.exe", 0),
            row(110_000, "code.exe", 0),
        ];
        let summary = compute_summary(&rows, 290_000, 500_000);

        assert_eq!(summary.total_active_minutes, 5);
        assert_eq!(
            summary.entries,
            vec![
                ActivityEntry {
                    process_name: "code.exe".to_string(),
                    duration_minutes: 3,
                },
                ActivityEntry {
                    process_name: "chrome.exe".to_string(),
                    duration_minutes: 2,
                },
            ]
        );
    }
}
