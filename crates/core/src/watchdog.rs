//! Keeps the widget alive across display sleep, monitor changes and a stuck page.
//!
//! When the screens go to sleep Windows may drop the monitors, move the window to another
//! one or leave it off screen, the shell may forget the strip's app bar, and WebView2 may
//! lose its page. The desktop shell polls a few facts every couple of seconds and this
//! pure state machine says what to do. Times are wall-clock milliseconds.

use crate::Rect;

/// A gap this long between two polls means the computer slept.
pub const SLEEP_GAP_MS: u64 = 30_000;
/// Wait this long after the last display change before placing the window again.
pub const SETTLE_MS: u64 = 3_000;
/// After a recovery or a page reload, give the page this long before judging it.
pub const GRACE_MS: u64 = 30_000;
/// The page sends a heartbeat every 10 s; WebView2 may slow a hidden page's timers to
/// once a minute, so only a much longer silence counts as a lost page.
pub const PAGE_STALE_MS: u64 = 180_000;
/// At most one page reload in this time.
pub const RELOAD_EVERY_MS: u64 = 300_000;
/// The window's thread did not answer this many polls in a row: restart the app.
pub const UI_SILENT_POLLS: u32 = 3;

/// What the shell saw on one poll.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    pub now_ms: u64,
    /// Every monitor's rectangle. Empty while all displays are gone.
    pub displays: Vec<Rect>,
    /// The widget's rectangle while it is visible; `None` while hidden.
    pub window: Option<Rect>,
    /// The window's thread answered a message in time.
    pub ui_answers: bool,
    /// When the page last sent a heartbeat (`None`: not yet).
    pub heartbeat_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchAction {
    /// Place the window again (fresh app bar, saved monitor), with the reason for the log.
    Recover(String),
    /// Reload the page.
    ReloadPage(String),
    /// The window's thread hangs: start a new copy and quit.
    Restart(String),
}

#[derive(Debug, Default)]
pub struct Watchdog {
    started_ms: Option<u64>,
    last_poll_ms: Option<u64>,
    displays: Option<Vec<Rect>>,
    settle_at: Option<(u64, String)>,
    grace_until: u64,
    last_reload_ms: Option<u64>,
    silent: u32,
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

impl Watchdog {
    pub fn new() -> Self {
        Self::default()
    }

    /// True while displays changed and the window should not be moved by anything else.
    pub fn settling(&self) -> bool {
        self.settle_at.is_some()
    }

    /// The displays as last seen (`None` before the first poll).
    pub fn displays(&self) -> Option<&[Rect]> {
        self.displays.as_deref()
    }

    /// A recovery was done outside the watchdog (the tray): start the grace time.
    pub fn recovered(&mut self, now_ms: u64) {
        self.settle_at = None;
        self.grace_until = now_ms + GRACE_MS;
    }

    pub fn step(&mut self, seen: &Observation) -> Vec<WatchAction> {
        let now = seen.now_ms;
        let mut actions = Vec::new();
        let started = *self.started_ms.get_or_insert(now);

        if let Some(last) = self.last_poll_ms {
            if now.saturating_sub(last) > SLEEP_GAP_MS {
                self.settle_at = Some((now + SETTLE_MS, "the computer woke up".into()));
            }
        }
        self.last_poll_ms = Some(now);

        match &self.displays {
            Some(known) if *known != seen.displays => {
                let reason = if seen.displays.is_empty() {
                    "all displays are gone".to_string()
                } else {
                    format!("the displays changed ({} now)", seen.displays.len())
                };
                self.settle_at = Some((now + SETTLE_MS, reason));
            }
            _ => {}
        }
        self.displays = Some(seen.displays.clone());

        // The window's thread first: nothing else can work while it hangs.
        if seen.ui_answers {
            self.silent = 0;
        } else {
            self.silent += 1;
            if self.silent >= UI_SILENT_POLLS {
                self.silent = 0;
                actions.push(WatchAction::Restart(
                    "the widget window stopped answering".into(),
                ));
                return actions;
            }
            return actions;
        }

        if seen.displays.is_empty() {
            return actions;
        }

        if let Some((at, reason)) = self.settle_at.clone() {
            if now >= at {
                self.settle_at = None;
                self.grace_until = now + GRACE_MS;
                actions.push(WatchAction::Recover(reason));
            }
            return actions;
        }

        let Some(window) = seen.window else {
            return actions;
        };
        if !seen.displays.iter().any(|screen| overlaps(*screen, window)) {
            self.grace_until = now + GRACE_MS;
            actions.push(WatchAction::Recover("the widget was off screen or hidden by the system".into()));
            return actions;
        }

        if now < self.grace_until {
            return actions;
        }
        let beat = seen.heartbeat_ms.unwrap_or(started);
        let recently_reloaded = self
            .last_reload_ms
            .is_some_and(|at| now.saturating_sub(at) < RELOAD_EVERY_MS);
        if now.saturating_sub(beat) > PAGE_STALE_MS && !recently_reloaded {
            self.last_reload_ms = Some(now);
            self.grace_until = now + GRACE_MS;
            actions.push(WatchAction::ReloadPage(format!(
                "the widget page was silent for {} s",
                now.saturating_sub(beat) / 1000
            )));
        }
        actions
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect { x: 0, y: 0, w: 3840, h: 2160 };
    const SIDE: Rect = Rect { x: 3840, y: 0, w: 1920, h: 1080 };
    const BAR: Rect = Rect { x: 0, y: 2080, w: 3840, h: 32 };

    fn seen(now_ms: u64, displays: Vec<Rect>) -> Observation {
        Observation {
            now_ms,
            displays,
            window: Some(BAR),
            ui_answers: true,
            heartbeat_ms: Some(now_ms),
        }
    }

    #[test]
    fn steady_screens_need_nothing() {
        let mut dog = Watchdog::new();
        for t in 0..100 {
            assert!(dog.step(&seen(t * 2000, vec![SCREEN, SIDE])).is_empty());
        }
        assert!(!dog.settling());
    }

    #[test]
    fn display_change_recovers_once_after_it_settles() {
        let mut dog = Watchdog::new();
        dog.step(&seen(0, vec![SCREEN, SIDE]));
        // The screens sleep: monitors drop out, one after the other.
        assert!(dog.step(&seen(2000, vec![SCREEN])).is_empty());
        assert!(dog.settling());
        assert!(dog.step(&seen(4000, vec![])).is_empty());
        // Still gone long after: nothing to place the window on.
        assert!(dog.step(&seen(60_000, vec![])).is_empty());
        // They wake up.
        assert!(dog.step(&seen(62_000, vec![SCREEN, SIDE])).is_empty());
        assert!(dog.step(&seen(64_000, vec![SCREEN, SIDE])).is_empty());
        let actions = dog.step(&seen(66_000, vec![SCREEN, SIDE]));
        assert_eq!(
            actions,
            vec![WatchAction::Recover("the displays changed (2 now)".into())]
        );
        assert!(!dog.settling());
        assert!(dog.step(&seen(68_000, vec![SCREEN, SIDE])).is_empty());
    }

    #[test]
    fn a_long_gap_means_sleep() {
        let mut dog = Watchdog::new();
        dog.step(&seen(0, vec![SCREEN]));
        assert!(dog.step(&seen(3_600_000, vec![SCREEN])).is_empty());
        let actions = dog.step(&seen(3_604_000, vec![SCREEN]));
        assert_eq!(
            actions,
            vec![WatchAction::Recover("the computer woke up".into())]
        );
    }

    #[test]
    fn off_screen_window_is_brought_back() {
        let mut dog = Watchdog::new();
        dog.step(&seen(0, vec![SCREEN]));
        let mut lost = seen(2000, vec![SCREEN]);
        lost.window = Some(Rect { x: -32000, y: -32000, w: 160, h: 28 });
        assert_eq!(
            dog.step(&lost),
            vec![WatchAction::Recover("the widget was off screen or hidden by the system".into())]
        );
    }

    #[test]
    fn hidden_window_is_left_alone() {
        let mut dog = Watchdog::new();
        let mut hidden = seen(0, vec![SCREEN]);
        hidden.window = None;
        hidden.heartbeat_ms = None;
        for t in 0..400 {
            hidden.now_ms = t * 2000;
            assert!(dog.step(&hidden).is_empty());
        }
    }

    #[test]
    fn silent_page_is_reloaded_at_most_every_five_minutes() {
        let mut dog = Watchdog::new();
        let mut reloads = Vec::new();
        for t in 0..=600 {
            let mut now = seen(t * 2000, vec![SCREEN]);
            now.heartbeat_ms = Some(0);
            for action in dog.step(&now) {
                if let WatchAction::ReloadPage(_) = action {
                    reloads.push(t * 2000);
                }
            }
        }
        assert_eq!(reloads.first(), Some(&182_000));
        for pair in reloads.windows(2) {
            assert!(pair[1] - pair[0] >= RELOAD_EVERY_MS);
        }
    }

    #[test]
    fn a_throttled_page_is_not_reloaded() {
        let mut dog = Watchdog::new();
        for t in 0..=600u64 {
            let mut now = seen(t * 2000, vec![SCREEN]);
            // A beat once a minute, as WebView2 does for a hidden page.
            now.heartbeat_ms = Some(t * 2000 / 60_000 * 60_000);
            assert!(dog.step(&now).is_empty(), "at {}", t * 2000);
        }
    }

    #[test]
    fn hung_window_restarts_after_three_silent_polls() {
        let mut dog = Watchdog::new();
        dog.step(&seen(0, vec![SCREEN]));
        let mut hung = seen(2000, vec![SCREEN]);
        hung.ui_answers = false;
        assert!(dog.step(&hung).is_empty());
        hung.now_ms = 9000;
        assert!(dog.step(&hung).is_empty());
        hung.now_ms = 16_000;
        assert_eq!(
            dog.step(&hung),
            vec![WatchAction::Restart("the widget window stopped answering".into())]
        );
        // One answer resets the count.
        let mut dog = Watchdog::new();
        dog.step(&hung);
        dog.step(&hung);
        dog.step(&seen(20_000, vec![SCREEN]));
        assert!(dog.step(&hung).is_empty());
    }

    #[test]
    fn tray_recovery_starts_the_grace_time() {
        let mut dog = Watchdog::new();
        dog.step(&seen(0, vec![SCREEN]));
        dog.step(&seen(2000, vec![SCREEN, SIDE]));
        assert!(dog.settling());
        dog.recovered(3000);
        assert!(!dog.settling());
        // A page silent since the start would be reloaded at 182 s; a recovery at 170 s
        // holds that off for the grace time.
        let mut first = None;
        for t in 2..=200u64 {
            if t * 2000 == 170_000 {
                dog.recovered(170_000);
            }
            let mut now = seen(t * 2000, vec![SCREEN, SIDE]);
            now.heartbeat_ms = Some(0);
            if !dog.step(&now).is_empty() && first.is_none() {
                first = Some(t * 2000);
            }
        }
        assert_eq!(first, Some(200_000));
    }
}
