//! Pure 1/0 state machine for auto-starting a provider's 5-hour reset countdown.
//!
//! A 5-hour subscription window stays idle (0% used, no active countdown) until the first
//! tokens are sent. When the user opts in, the widget sends one tiny message ("hi") to kick
//! off the countdown and sets a persistent `1` guard in `cache.json` *before* running the
//! CLI so a crash, failure, timeout, or still-idle follow-up read can never loop. Once the
//! 5-hour window reports active (`used > 0` or a future `resetsAt`), the guard resets to `0`
//! for the next idle cycle.

use chrono::{DateTime, Utc};

use crate::model::ProviderSnapshot;

const USED_EPSILON: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FiveHourState {
    /// No `five_hour` window, or the read is not healthy (`!installed`, `issue.is_some()`,
    /// `stale`, or an unparseable reset timestamp).
    Unknown,
    /// Healthy read with `five_hour`, `used <= 1e-6`, and `resets_at` absent or `<= now`.
    Idle,
    /// Healthy read with `five_hour`, and either `used > 1e-6` or `resets_at > now`.
    Active,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CounterAction {
    /// Do not send the mini-message. Persist `next_flag` (`0` or `1`).
    Skip { next_flag: u8 },
    /// Send the mini-message once. The caller must persist `next_flag` (`1`) and
    /// `counter_start_at` to `cache.json` BEFORE spawning the CLI.
    Start { next_flag: u8 },
}

/// Classifies the provider's 5-hour window from a snapshot at `now`.
pub fn classify_five_hour(snapshot: &ProviderSnapshot, now: DateTime<Utc>) -> FiveHourState {
    if !snapshot.installed || snapshot.issue.is_some() || snapshot.stale {
        return FiveHourState::Unknown;
    }
    let Some(window) = snapshot.windows.iter().find(|w| w.id == "five_hour") else {
        return FiveHourState::Unknown;
    };
    if !window.used.is_finite() {
        return FiveHourState::Unknown;
    }
    let future_reset = match window.resets_at.as_deref() {
        None => false,
        Some(text) => match DateTime::parse_from_rfc3339(text) {
            Ok(dt) => dt.with_timezone(&Utc) > now,
            Err(_) => return FiveHourState::Unknown,
        },
    };
    if window.used > USED_EPSILON || future_reset {
        FiveHourState::Active
    } else {
        FiveHourState::Idle
    }
}

/// Decides whether to send the auto-start mini-message and what 1/0 guard flag to store.
///
/// - Active -> always `Skip { next_flag: 0 }` (resets the guard for the next idle cycle).
/// - Idle + `enabled_for_provider` + `current_flag == 0` -> `Start { next_flag: 1 }`.
/// - Idle + (`!enabled_for_provider` or `current_flag != 0`) -> `Skip { next_flag }`.
/// - Unknown -> `Skip { next_flag }` (leaves the normalized 0/1 guard untouched).
pub fn evaluate_counter_start(
    snapshot: &ProviderSnapshot,
    current_flag: u8,
    enabled_for_provider: bool,
    now: DateTime<Utc>,
) -> CounterAction {
    let flag = if current_flag == 0 { 0 } else { 1 };
    match classify_five_hour(snapshot, now) {
        FiveHourState::Active => CounterAction::Skip { next_flag: 0 },
        FiveHourState::Idle => {
            if enabled_for_provider && flag == 0 {
                CounterAction::Start { next_flag: 1 }
            } else {
                CounterAction::Skip { next_flag: flag }
            }
        }
        FiveHourState::Unknown => CounterAction::Skip { next_flag: flag },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Issue, WindowReading};
    use chrono::TimeZone;

    fn at(hour: u32, minute: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 1, 1, hour, minute, 0).unwrap()
    }

    fn snap(windows: Vec<WindowReading>) -> ProviderSnapshot {
        ProviderSnapshot {
            id: "claude-code".into(),
            name: "Anthropic".into(),
            tile: "AN".into(),
            color: "217, 89, 38".into(),
            plan: Some("Max".into()),
            updated_at: Some("2026-01-01T10:00:00Z".into()),
            windows,
            money: Vec::new(),
            issue: None,
            stale: false,
            installed: true,
        }
    }

    fn five_hour(used: f64, resets_at: Option<&str>) -> WindowReading {
        WindowReading {
            id: "five_hour".into(),
            label: "5 h window".into(),
            used,
            resets_at: resets_at.map(str::to_string),
        }
    }

    fn weekly(used: f64) -> WindowReading {
        WindowReading {
            id: "seven_day".into(),
            label: "Week".into(),
            used,
            resets_at: Some("2026-01-05T10:00:00Z".into()),
        }
    }

    #[test]
    fn idle_with_flag_zero_starts_and_sets_flag_one() {
        let now = at(10, 0);
        // No reset time and 0% used -> idle
        let s = snap(vec![five_hour(0.0, None), weekly(0.25)]);
        assert_eq!(classify_five_hour(&s, now), FiveHourState::Idle);
        assert_eq!(
            evaluate_counter_start(&s, 0, true, now),
            CounterAction::Start { next_flag: 1 }
        );

        // Expired reset time (<= now) and 0% used -> also idle
        let expired = snap(vec![five_hour(0.0, Some("2026-01-01T10:00:00Z"))]);
        assert_eq!(classify_five_hour(&expired, now), FiveHourState::Idle);
        assert_eq!(
            evaluate_counter_start(&expired, 0, true, now),
            CounterAction::Start { next_flag: 1 }
        );
    }

    #[test]
    fn idle_with_flag_one_skips_and_never_loops() {
        let now = at(10, 0);
        let idle = snap(vec![five_hour(0.0, None)]);
        assert_eq!(
            evaluate_counter_start(&idle, 1, true, now),
            CounterAction::Skip { next_flag: 1 }
        );
        // Even a corrupted non-zero flag is treated safely as 1 (never loops).
        assert_eq!(
            evaluate_counter_start(&idle, 7, true, now),
            CounterAction::Skip { next_flag: 1 }
        );
    }

    #[test]
    fn followup_read_still_idle_keeps_flag_one() {
        let now = at(10, 1);
        let still_idle = snap(vec![five_hour(0.0, None)]);
        // Follow-up read evaluates with flag already persisted as 1 (and disabled).
        assert_eq!(
            evaluate_counter_start(&still_idle, 1, false, now),
            CounterAction::Skip { next_flag: 1 }
        );
        // Next scheduled refresh 15 min later while still idle also skips.
        assert_eq!(
            evaluate_counter_start(&still_idle, 1, true, at(10, 16)),
            CounterAction::Skip { next_flag: 1 }
        );
    }

    #[test]
    fn active_window_resets_flag_to_zero_and_next_idle_triggers_again() {
        let now = at(10, 1);
        // Active via future reset time even if used is still 0%
        let active_by_reset = snap(vec![five_hour(0.0, Some("2026-01-01T15:00:00Z"))]);
        assert_eq!(classify_five_hour(&active_by_reset, now), FiveHourState::Active);
        assert_eq!(
            evaluate_counter_start(&active_by_reset, 1, true, now),
            CounterAction::Skip { next_flag: 0 }
        );

        // Active via used > 0 even without reset time
        let active_by_used = snap(vec![five_hour(0.01, None)]);
        assert_eq!(classify_five_hour(&active_by_used, now), FiveHourState::Active);
        assert_eq!(
            evaluate_counter_start(&active_by_used, 1, false, now),
            CounterAction::Skip { next_flag: 0 }
        );

        // After the 5h window expires and goes idle again, flag is 0 so it sends once.
        let later = at(15, 5);
        let next_idle = snap(vec![five_hour(0.0, Some("2026-01-01T15:00:00Z"))]);
        assert_eq!(
            evaluate_counter_start(&next_idle, 0, true, later),
            CounterAction::Start { next_flag: 1 }
        );
    }

    #[test]
    fn failure_or_unhealthy_reads_preserve_flag_and_skip() {
        let now = at(10, 0);
        let mut with_issue = snap(vec![five_hour(0.0, None)]);
        with_issue.issue = Some(Issue {
            code: "timeout".into(),
            detail: None,
        });
        assert_eq!(classify_five_hour(&with_issue, now), FiveHourState::Unknown);
        assert_eq!(
            evaluate_counter_start(&with_issue, 1, true, now),
            CounterAction::Skip { next_flag: 1 }
        );
        assert_eq!(
            evaluate_counter_start(&with_issue, 0, true, now),
            CounterAction::Skip { next_flag: 0 }
        );

        let mut not_installed = snap(vec![five_hour(0.0, None)]);
        not_installed.installed = false;
        assert_eq!(
            evaluate_counter_start(&not_installed, 0, true, now),
            CounterAction::Skip { next_flag: 0 }
        );

        let mut stale = snap(vec![five_hour(0.0, None)]);
        stale.stale = true;
        assert_eq!(
            evaluate_counter_start(&stale, 0, true, now),
            CounterAction::Skip { next_flag: 0 }
        );

        let bad_reset = snap(vec![five_hour(0.0, Some("not-a-timestamp"))]);
        assert_eq!(classify_five_hour(&bad_reset, now), FiveHourState::Unknown);
        assert_eq!(
            evaluate_counter_start(&bad_reset, 0, true, now),
            CounterAction::Skip { next_flag: 0 }
        );
    }

    #[test]
    fn weekly_only_provider_skips() {
        let now = at(10, 0);
        let weekly_only = snap(vec![weekly(0.0)]);
        assert_eq!(classify_five_hour(&weekly_only, now), FiveHourState::Unknown);
        assert_eq!(
            evaluate_counter_start(&weekly_only, 0, true, now),
            CounterAction::Skip { next_flag: 0 }
        );
    }

    #[test]
    fn disabled_provider_skips_idle_but_still_resets_when_active() {
        let now = at(10, 0);
        let idle = snap(vec![five_hour(0.0, None)]);
        assert_eq!(
            evaluate_counter_start(&idle, 0, false, now),
            CounterAction::Skip { next_flag: 0 }
        );
        assert_eq!(
            evaluate_counter_start(&idle, 1, false, now),
            CounterAction::Skip { next_flag: 1 }
        );

        let active = snap(vec![five_hour(0.1, Some("2026-01-01T15:00:00Z"))]);
        assert_eq!(
            evaluate_counter_start(&active, 1, false, now),
            CounterAction::Skip { next_flag: 0 }
        );
    }
}
