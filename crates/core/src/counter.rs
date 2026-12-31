//! Decides when to start a provider's 5-hour countdown with a mini-message, and when to say
//! that it did not work.
//!
//! A 5-hour subscription window stays idle until the first tokens are sent. When the user opts
//! in, the widget sends one tiny message ("hi"). Two guards keep it from spending the limits:
//!
//! - a `1`/`0` flag in `cache.json`: `1` = sent for this idle window, back to `0` once the
//!   window runs;
//! - the hard cap `MIN_GAP` between two messages of one provider, kept in `counter-start.txt`
//!   and checked under a file lock. It holds with a lost or broken `cache.json`, a second
//!   widget on this PC, and a CLI whose readings jump between idle and running.

use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};

use crate::cache::CacheRow;
use crate::model::{Issue, ProviderSnapshot};

const USED_EPSILON: f64 = 1e-6;
/// Shorter than 5 h, because a provider may round the start of a window down to the hour.
const MIN_GAP: TimeDelta = TimeDelta::hours(4);
/// How long after a message a window may still look idle before the row says so.
const START_GRACE: TimeDelta = TimeDelta::minutes(10);
/// A 0% window with (almost) all of its 5 hours ahead has not started: some sources report
/// "now + 5 h" for as long as nothing is used.
const FULL_WINDOW: TimeDelta = TimeDelta::minutes(299);
const CLAIM_FILE: &str = "counter-start.txt";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FiveHourState {
    /// No `five_hour` window, or the read is not healthy (`!installed`, `issue.is_some()`,
    /// `stale`, or an unparseable reset timestamp).
    Unknown,
    /// Healthy read, 0% used, and no countdown running.
    Idle,
    /// Healthy read with something used or a countdown running.
    Active,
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
    let left = match window.resets_at.as_deref() {
        None => TimeDelta::zero(),
        Some(text) => match time(text) {
            Some(at) => at - now,
            None => return FiveHourState::Unknown,
        },
    };
    let running = left > TimeDelta::zero() && left < FULL_WINDOW;
    if window.used > USED_EPSILON || running {
        FiveHourState::Active
    } else {
        FiveHourState::Idle
    }
}

/// With the weekly limit used up a message can only fail, or cost extra usage.
fn week_used_up(snapshot: &ProviderSnapshot, now: DateTime<Utc>) -> bool {
    snapshot.windows.iter().any(|window| {
        window.id == "seven_day"
            && window.used >= 0.995
            && window.resets_at.as_deref().and_then(time).is_none_or(|at| at > now)
    })
}

/// Updates the guard after a limits read and puts a start that did not work on the row.
/// `true` = send the message now, if `claim_counter_start` allows it.
pub fn counter_after_read(row: &mut CacheRow, enabled: bool, now: DateTime<Utc>) -> bool {
    let state = classify_five_hour(&row.snapshot, now);
    if state == FiveHourState::Active {
        row.counter_start_flag = 0;
    }
    if state == FiveHourState::Active || !enabled {
        row.counter_start_error = None;
    }
    if !enabled {
        return false;
    }
    if state == FiveHourState::Idle {
        let sent = row.counter_start_at.as_deref().and_then(time);
        let recent = sent.is_some_and(|at| too_soon(at, now));
        if (row.counter_start_flag == 0 || !recent) && !week_used_up(&row.snapshot, now) {
            return true;
        }
        let waited = sent.is_some_and(|at| now - at >= START_GRACE);
        if row.counter_start_flag != 0 && recent && waited && row.counter_start_error.is_none() {
            row.counter_start_error = Some(Issue {
                code: "counter-idle".into(),
                detail: None,
            });
        }
    }
    show_counter_error(row);
    false
}

/// The message was not sent or failed. The row says so until the window runs.
pub fn counter_failed(row: &mut CacheRow, reason: String) {
    row.counter_start_error = Some(Issue {
        code: "counter-failed".into(),
        detail: Some(reason),
    });
    show_counter_error(row);
}

/// A failed limits read has its own reason, which comes first.
fn show_counter_error(row: &mut CacheRow) {
    if row.snapshot.issue.is_none() {
        row.snapshot.issue = row.counter_start_error.clone();
    }
}

/// Records that `id`'s message is being sent now. `Ok(Some(time))` = one was already sent at
/// `time`, less than `MIN_GAP` ago: do not send. Must succeed before the CLI starts.
pub fn claim_counter_start(
    dir: &Path,
    id: &str,
    now: DateTime<Utc>,
) -> Result<Option<DateTime<Utc>>, String> {
    let fail = |err: std::io::Error| format!("{CLAIM_FILE}: {err}");
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join(CLAIM_FILE))
        .map_err(fail)?;
    // Released when `file` is dropped, also after a crash.
    file.lock().map_err(fail)?;
    let changed = file.metadata().and_then(|meta| meta.modified()).map_err(fail)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(fail)?;
    let text = String::from_utf8_lossy(&bytes);
    let mut kept = String::new();
    let mut sent = None;
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        match line.split_once('=').map(|(name, at)| (name, time(at.trim()))) {
            Some((name, Some(at))) if name == id => sent = Some(at),
            Some((_, Some(_))) => kept.push_str(&format!("{line}\n")),
            // Unreadable: it may have been this provider's, sent when the file last changed.
            _ => sent = sent.or(Some(changed.into())),
        }
    }
    if let Some(at) = sent.filter(|at| too_soon(*at, now)) {
        return Ok(Some(at));
    }
    kept.push_str(&format!("{id}={}\n", now.to_rfc3339_opts(SecondsFormat::Secs, true)));
    file.seek(SeekFrom::Start(0)).map_err(fail)?;
    file.set_len(0).map_err(fail)?;
    file.write_all(kept.as_bytes()).map_err(fail)?;
    file.sync_all().map_err(fail)?;
    Ok(None)
}

/// Also for a time in the near future: the clock was moved back a little.
fn too_soon(sent: DateTime<Utc>, now: DateTime<Utc>) -> bool {
    (now - sent).abs() < MIN_GAP
}

fn time(text: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(text)
        .ok()
        .map(|time| time.with_timezone(&Utc))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::WindowReading;
    use chrono::TimeZone;

    fn at(hour: u32, minute: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 1, 1, hour, minute, 0).unwrap()
    }

    fn window(id: &str, used: f64, resets_at: Option<DateTime<Utc>>) -> WindowReading {
        WindowReading {
            id: id.into(),
            label: id.into(),
            used,
            resets_at: resets_at.map(|time| time.to_rfc3339()),
        }
    }

    fn snap(windows: Vec<WindowReading>) -> ProviderSnapshot {
        ProviderSnapshot {
            id: "claude-code".into(),
            name: "Anthropic".into(),
            tile: "AN".into(),
            color: "217, 89, 38".into(),
            plan: None,
            updated_at: None,
            windows,
            money: Vec::new(),
            issue: None,
            stale: false,
            installed: true,
        }
    }

    fn row(windows: Vec<WindowReading>, flag: u8, sent: Option<DateTime<Utc>>) -> CacheRow {
        CacheRow {
            snapshot: snap(windows),
            hold: false,
            attempts: 0,
            started_at: None,
            next_at: None,
            counter_start_flag: flag,
            counter_start_at: sent.map(|time| time.to_rfc3339()),
            counter_start_error: None,
        }
    }

    fn idle() -> Vec<WindowReading> {
        vec![window("five_hour", 0.0, None)]
    }

    fn code(row: &CacheRow) -> Option<&str> {
        row.snapshot.issue.as_ref().map(|issue| issue.code.as_str())
    }

    #[test]
    fn a_window_is_idle_until_something_is_used_or_a_countdown_runs() {
        let state = |used, reset| classify_five_hour(&snap(vec![window("five_hour", used, reset)]), at(10, 0));
        assert_eq!(state(0.0, None), FiveHourState::Idle);
        assert_eq!(state(0.0, Some(at(10, 0))), FiveHourState::Idle);
        assert_eq!(state(0.0, Some(at(14, 40))), FiveHourState::Active);
        assert_eq!(state(0.01, None), FiveHourState::Active);
        // "now + 5 h" at 0% is a window that has not started.
        assert_eq!(state(0.0, Some(at(15, 0))), FiveHourState::Idle);
        assert_eq!(state(0.01, Some(at(15, 0))), FiveHourState::Active);
    }

    #[test]
    fn an_unhealthy_read_never_sends_and_keeps_the_flag() {
        let now = at(10, 0);
        let broken: [fn(&mut ProviderSnapshot); 5] = [
            |s| s.issue = Some(Issue { code: "timeout".into(), detail: None }),
            |s| s.installed = false,
            |s| s.stale = true,
            |s| s.windows[0].resets_at = Some("not-a-timestamp".into()),
            |s| s.windows[0].id = "seven_day".into(),
        ];
        for change in broken {
            for flag in [0, 1] {
                let mut row = row(idle(), flag, None);
                change(&mut row.snapshot);
                assert!(!counter_after_read(&mut row, true, now));
                assert_eq!(row.counter_start_flag, flag);
            }
        }
    }

    #[test]
    fn an_idle_window_starts_once_and_again_only_after_the_gap() {
        assert!(counter_after_read(&mut row(idle(), 0, None), true, at(10, 0)));
        assert!(!counter_after_read(&mut row(idle(), 0, None), false, at(10, 0)));
        // Sent at 10:00 and still idle: one failure must not switch the feature off for good.
        assert!(!counter_after_read(&mut row(idle(), 1, Some(at(10, 0))), true, at(13, 59)));
        assert!(counter_after_read(&mut row(idle(), 1, Some(at(10, 0))), true, at(14, 0)));
    }

    #[test]
    fn a_running_window_clears_the_flag_and_the_error() {
        let mut row = row(vec![window("five_hour", 0.01, Some(at(14, 0)))], 1, Some(at(9, 0)));
        row.counter_start_error = Some(Issue { code: "counter-idle".into(), detail: None });
        assert!(!counter_after_read(&mut row, true, at(10, 0)));
        assert_eq!(row.counter_start_flag, 0);
        assert_eq!(row.counter_start_error, None);
        assert_eq!(code(&row), None);
    }

    #[test]
    fn a_used_up_week_sends_nothing() {
        let mut windows = idle();
        windows.push(window("seven_day", 1.0, Some(at(20, 0))));
        assert!(!counter_after_read(&mut row(windows.clone(), 0, None), true, at(10, 0)));
        // After the weekly reset it is an ordinary idle window again.
        assert!(counter_after_read(&mut row(windows, 0, None), true, at(20, 1)));
    }

    #[test]
    fn a_window_that_stays_idle_after_the_message_is_an_error_on_the_row() {
        let mut row = row(idle(), 1, Some(at(10, 0)));
        assert!(!counter_after_read(&mut row, true, at(10, 1)));
        assert_eq!(code(&row), None);
        assert!(!counter_after_read(&mut row, true, at(10, 15)));
        assert_eq!(code(&row), Some("counter-idle"));
    }

    #[test]
    fn a_failure_stays_on_the_row_after_later_good_reads() {
        let mut row = row(idle(), 1, Some(at(10, 0)));
        counter_failed(&mut row, "exit 1: no login".into());
        for minute in [1, 16, 31] {
            row.snapshot = snap(idle());
            assert!(!counter_after_read(&mut row, true, at(10, minute)));
            assert_eq!(code(&row), Some("counter-failed"));
        }
        // Switched off: nothing to complain about.
        row.snapshot = snap(idle());
        assert!(!counter_after_read(&mut row, false, at(10, 40)));
        assert_eq!(code(&row), None);
    }

    #[test]
    fn the_claim_is_the_hard_cap() {
        let dir = std::env::temp_dir().join(format!("ai-limits-claim-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(claim_counter_start(&dir, "codex", at(10, 0)), Ok(None));
        assert_eq!(claim_counter_start(&dir, "codex", at(13, 59)), Ok(Some(at(10, 0))));
        // The clock went back an hour.
        assert_eq!(claim_counter_start(&dir, "codex", at(9, 0)), Ok(Some(at(10, 0))));
        assert_eq!(claim_counter_start(&dir, "grok", at(10, 5)), Ok(None));
        assert_eq!(claim_counter_start(&dir, "codex", at(14, 0)), Ok(None));
        assert_eq!(claim_counter_start(&dir, "grok", at(14, 1)), Ok(Some(at(10, 5))));
        // A broken file counts as "just sent".
        std::fs::write(dir.join(CLAIM_FILE), [0xff, 0xfe, b'x']).unwrap();
        assert!(claim_counter_start(&dir, "codex", Utc::now()).unwrap().is_some());
        assert!(claim_counter_start(&dir.join("missing"), "codex", at(10, 0)).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn of_many_widgets_at_once_only_one_gets_the_claim() {
        let dir = std::env::temp_dir().join(format!("ai-limits-claims-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let dir = dir.clone();
                std::thread::spawn(move || claim_counter_start(&dir, "codex", at(10, 0)).unwrap())
            })
            .collect();
        let won = threads.into_iter().filter_map(|t| t.join().unwrap().is_none().then_some(())).count();
        assert_eq!(won, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
