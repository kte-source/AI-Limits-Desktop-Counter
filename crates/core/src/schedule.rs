//! When the next CLI read is due. The bridge and demo mode are decided by the shell.

use chrono::{DateTime, TimeDelta, Utc};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub attempts: u32,
    pub hold: bool,
    pub next_at: Option<DateTime<Utc>>,
    pub started_at: DateTime<Utc>,
}

pub fn slot_at_start(
    now: DateTime<Utc>,
    on_start: bool,
    enabled: bool,
    interval_minutes: u32,
) -> Slot {
    let next_at = if on_start {
        Some(now)
    } else if enabled {
        Some(now + TimeDelta::minutes(i64::from(interval_minutes.max(1))))
    } else {
        None
    };
    Slot {
        attempts: 0,
        hold: false,
        next_at,
        started_at: now,
    }
}

pub fn due(now: DateTime<Utc>, slot: &Slot) -> bool {
    !slot.hold && slot.next_at.is_some_and(|at| at <= now)
}

pub fn after_success(
    now: DateTime<Utc>,
    slot: &Slot,
    enabled: bool,
    interval_minutes: u32,
) -> Slot {
    Slot {
        attempts: 0,
        hold: false,
        next_at: if enabled {
            Some(now + TimeDelta::minutes(i64::from(interval_minutes.max(1))))
        } else {
            None
        },
        started_at: slot.started_at,
    }
}

/// `retries_minutes` count from the first failure in a row, so each wait is the step from the
/// previous entry. `now` is when the read ended. `retryable` is false for "no subscription":
/// those are not retried.
pub fn after_failure(
    now: DateTime<Utc>,
    slot: &Slot,
    retryable: bool,
    retries_minutes: &[u32],
    enabled: bool,
    interval_minutes: u32,
) -> Slot {
    if !retryable {
        return Slot {
            attempts: slot.attempts,
            hold: true,
            next_at: None,
            started_at: slot.started_at,
        };
    }
    let attempts = slot.attempts.saturating_add(1);
    let index = attempts as usize - 1;
    let next_at = if let Some(minutes) = retries_minutes.get(index) {
        let before = index.checked_sub(1).map_or(0, |previous| retries_minutes[previous]);
        Some(now + TimeDelta::minutes(i64::from(minutes.saturating_sub(before).max(1))))
    } else if enabled {
        Some(now + TimeDelta::minutes(i64::from(interval_minutes.max(1))))
    } else {
        None
    };
    Slot {
        attempts,
        hold: false,
        next_at,
        started_at: slot.started_at,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(hour: u32, minute: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 1, 1, hour, minute, 0).unwrap()
    }

    #[test]
    fn the_first_read_is_due_when_start_is_on() {
        let slot = slot_at_start(at(10, 0), true, true, 15);
        assert!(due(at(10, 0), &slot));
    }

    #[test]
    fn a_failure_retries_at_one_minute_then_three_then_the_interval() {
        let start = slot_at_start(at(10, 0), true, true, 15);
        let once = after_failure(at(10, 0), &start, true, &[1, 3], true, 15);
        assert_eq!(once.next_at, Some(at(10, 1)));
        assert!(due(at(10, 1), &once));
        let twice = after_failure(at(10, 1), &once, true, &[1, 3], true, 15);
        assert_eq!(twice.next_at, Some(at(10, 3)));
        let later = after_failure(at(10, 3), &twice, true, &[1, 3], true, 15);
        assert_eq!(later.next_at, Some(at(10, 18)));
    }

    #[test]
    fn a_failure_hours_after_the_start_waits_before_each_retry() {
        let start = slot_at_start(at(10, 0), true, true, 15);
        let good = after_success(at(10, 0), &start, true, 15);
        let once = after_failure(at(14, 0), &good, true, &[1, 3], true, 15);
        assert_eq!(once.next_at, Some(at(14, 1)));
        let twice = after_failure(at(14, 1), &once, true, &[1, 3], true, 15);
        assert_eq!(twice.next_at, Some(at(14, 3)));
        let later = after_failure(at(14, 3), &twice, true, &[1, 3], true, 15);
        assert_eq!(later.next_at, Some(at(14, 18)));
    }

    #[test]
    fn no_subscription_is_not_retried() {
        let start = slot_at_start(at(10, 0), true, true, 15);
        let held = after_failure(at(10, 0), &start, false, &[1, 3], true, 15);
        assert!(held.hold);
        assert!(!due(at(12, 0), &held));
    }

    #[test]
    fn a_success_waits_for_the_interval() {
        let start = slot_at_start(at(10, 0), true, true, 15);
        let next = after_success(at(10, 0), &start, true, 15);
        assert_eq!(next.next_at, Some(at(10, 15)));
        assert!(!due(at(10, 14), &next));
    }
}
