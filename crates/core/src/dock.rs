//! Where a docked widget sits on a monitor's work area.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dock {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Free,
}

impl Dock {
    pub fn parse(value: &str) -> Self {
        match value {
            "top-left" => Self::TopLeft,
            "top-right" => Self::TopRight,
            "bottom-left" => Self::BottomLeft,
            "bottom-right" => Self::BottomRight,
            _ => Self::Free,
        }
    }
}

/// Top-left of the window. `margin` and sizes are in the same pixel space as `work`.
///
/// `margin` is the gap between the work area's edge and the window's edge. It may be
/// negative: the widget window has an invisible border (for the resize handles) around
/// its visible panel, so a docked window is pushed that far past the work area's edge to
/// make the gap the user set the gap they see. A window never goes further out than that.
pub fn dock_position(work: Rect, win_w: i32, win_h: i32, margin: i32, dock: Dock) -> (i32, i32) {
    let win_w = win_w.max(1);
    let win_h = win_h.max(1);
    let slack = (-margin).max(0);
    let (mut x, mut y) = match dock {
        Dock::Free | Dock::TopLeft => (work.x + margin, work.y + margin),
        Dock::TopRight => (work.x + work.w - win_w - margin, work.y + margin),
        Dock::BottomLeft => (work.x + margin, work.y + work.h - win_h - margin),
        Dock::BottomRight => (
            work.x + work.w - win_w - margin,
            work.y + work.h - win_h - margin,
        ),
    };
    let max_x = work.x + work.w - win_w + slack;
    let max_y = work.y + work.h - win_h + slack;
    let min_x = work.x - slack;
    let min_y = work.y - slack;
    if max_x >= min_x {
        x = x.clamp(min_x, max_x);
    } else {
        x = work.x;
    }
    if max_y >= min_y {
        y = y.clamp(min_y, max_y);
    } else {
        y = work.y;
    }
    (x, y)
}

/// Where the one-line bar of the dock button goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarPlace {
    /// Over the empty part of a bottom taskbar (Windows 11 has no API for taskbar widgets,
    /// so the bar is a topmost window drawn over it).
    OnTaskbar,
    /// A strip along the bottom of the work area, just above the taskbar.
    AboveTaskbar,
}

impl BarPlace {
    pub fn parse(value: &str) -> Self {
        match value {
            "above-taskbar" => Self::AboveTaskbar,
            _ => Self::OnTaskbar,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::OnTaskbar => "on-taskbar",
            Self::AboveTaskbar => "above-taskbar",
        }
    }
}

/// A bar the user moved or resized: its left edge from the monitor's left edge, and width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarSpot {
    pub offset: i32,
    pub width: i32,
}

/// A saved width that means "as wide as the work area", whatever the monitor's size: a
/// strip the user stretched across the whole screen stays full width when a monitor comes
/// back from sleep at another resolution for a moment.
pub const FULL_WIDTH: i32 = i32::MAX / 4;

/// The spot to save for a bar the user left at `x` with width `w`. A strip above the
/// taskbar that covers the whole work area width (within a few pixels) is saved as
/// `FULL_WIDTH`.
pub fn bar_spot_for(place: BarPlace, monitor: Rect, work: Rect, x: i32, w: i32) -> BarSpot {
    let full = place == BarPlace::AboveTaskbar && x <= work.x + 4 && x + w >= work.x + work.w - 4;
    BarSpot {
        offset: if full { work.x - monitor.x } else { x - monitor.x },
        width: if full { FULL_WIDTH } else { w.max(1) },
    }
}

/// Height of the strip above the taskbar, in CSS px (times the monitor scale).
pub const STRIP_HEIGHT: f64 = 32.0;
/// Room left for the Widgets (weather) button at the taskbar's left end.
const TASKBAR_LEFT_ROOM: f64 = 176.0;
/// Room kept free before a centered taskbar's icons begin.
const TASKBAR_ICONS_ROOM: f64 = 230.0;
const BAR_MIN_WIDTH: f64 = 160.0;
const BAR_DEFAULT_WIDTH: f64 = 620.0;
/// A taskbar thinner than this is treated as hidden (auto-hide leaves a pixel or two).
const TASKBAR_MIN_HEIGHT: f64 = 20.0;

/// The taskbar when it sits along the monitor's bottom edge: the part of the monitor below
/// the work area. `None` for a taskbar on another edge, or one that hides itself.
pub fn bottom_taskbar(monitor: Rect, work: Rect, scale: f64) -> Option<Rect> {
    let bottom = monitor.y + monitor.h;
    let work_bottom = work.y + work.h;
    let height = bottom - work_bottom;
    let full_width = work.x == monitor.x && work.w == monitor.w;
    if !full_width || (height as f64) < TASKBAR_MIN_HEIGHT * scale {
        return None;
    }
    Some(Rect { x: monitor.x, y: work_bottom, w: monitor.w, h: height })
}

/// The bar's window rectangle and where it really went: `OnTaskbar` falls back to
/// `AboveTaskbar` when there is no bottom taskbar to sit on. `scale` is the monitor's scale
/// factor; `saved` is the user's last move or resize for that place.
pub fn bar_rect(
    monitor: Rect,
    work: Rect,
    scale: f64,
    place: BarPlace,
    saved: Option<BarSpot>,
) -> (Rect, BarPlace) {
    let px = |css: f64| (css * scale).round() as i32;
    let taskbar = match place {
        BarPlace::OnTaskbar => bottom_taskbar(monitor, work, scale),
        BarPlace::AboveTaskbar => None,
    };
    let (area, y, h, place, default) = match taskbar {
        Some(bar) => {
            let offset = px(TASKBAR_LEFT_ROOM);
            let room = bar.w / 2 - offset - px(TASKBAR_ICONS_ROOM);
            let width = room.min(px(BAR_DEFAULT_WIDTH)).max(px(BAR_MIN_WIDTH));
            (bar, bar.y, bar.h, BarPlace::OnTaskbar, BarSpot { offset, width })
        }
        None => {
            let h = px(STRIP_HEIGHT);
            let y = work.y + work.h - h;
            (work, y, h, BarPlace::AboveTaskbar, BarSpot { offset: work.x - monitor.x, width: work.w })
        }
    };
    let spot = saved.unwrap_or(default);
    let min_w = px(BAR_MIN_WIDTH).min(area.w);
    let w = spot.width.clamp(min_w, area.w.max(min_w));
    let x = (monitor.x + spot.offset).clamp(area.x, area.x + area.w - w);
    (Rect { x, y, w, h }, place)
}

/// New top edge and height for a window whose height follows its content.
///
/// `want` is clamped between `min_h` and the work area's height (plus `slack`, the
/// invisible border that may hang past the edge). A window docked to a bottom corner keeps
/// its bottom edge; a top corner keeps its top edge; a free window keeps the edge nearer to
/// its side of the screen, so one dragged near the bottom grows upward. The result stays
/// inside the work area, as `dock_position` would place it.
pub fn fit_height(work: Rect, y: i32, h: i32, want: i32, min_h: i32, slack: i32, dock: Dock) -> (i32, i32) {
    let slack = slack.max(0);
    let max_h = (work.h + 2 * slack).max(min_h.max(1));
    let new_h = want.clamp(min_h.max(1), max_h);
    let keep_bottom = match dock {
        Dock::BottomLeft | Dock::BottomRight => true,
        Dock::TopLeft | Dock::TopRight => false,
        Dock::Free => {
            let middle = y as i64 * 2 + h as i64;
            middle > work.y as i64 * 2 + work.h as i64
        }
    };
    let mut new_y = if keep_bottom { y + h - new_h } else { y };
    let min_y = work.y - slack;
    let max_y = work.y + work.h + slack - new_h;
    if new_y > max_y {
        new_y = max_y;
    }
    if new_y < min_y {
        new_y = min_y;
    }
    (new_y, new_h)
}

/// The band a strip along the monitor's bottom edge asks the shell for (an app bar's
/// proposed rectangle). The shell moves it above the taskbar and other app bars.
pub fn strip_band(monitor: Rect, height: i32) -> Rect {
    let height = height.max(1);
    Rect { x: monitor.x, y: monitor.y + monitor.h - height, w: monitor.w, h: height }
}

/// The band after the shell answered a query: it keeps the bottom the shell gave and the
/// strip's own height.
pub fn settle_band(queried: Rect, height: i32) -> Rect {
    let height = height.max(1);
    let bottom = queried.y + queried.h;
    Rect { x: queried.x, y: bottom - height, w: queried.w, h: height }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_full_width_strip_stays_full_width_on_any_monitor() {
        let wide = Rect { x: 0, y: 0, w: 3840, h: 2160 };
        let wide_work = Rect { x: 0, y: 0, w: 3840, h: 2088 };
        let spot = super::bar_spot_for(BarPlace::AboveTaskbar, wide, wide_work, 0, 3840);
        assert_eq!(spot.width, super::FULL_WIDTH);
        // A moment after waking the monitor reports half the width, then the full one.
        let half = Rect { x: 0, y: 0, w: 1920, h: 1080 };
        let half_work = Rect { x: 0, y: 0, w: 1920, h: 1032 };
        let (rect, _) = bar_rect(half, half_work, 1.0, BarPlace::AboveTaskbar, Some(spot));
        assert_eq!((rect.x, rect.w), (0, 1920));
        let (rect, _) = bar_rect(wide, wide_work, 1.0, BarPlace::AboveTaskbar, Some(spot));
        assert_eq!((rect.x, rect.w), (0, 3840));
        // A second monitor to the right.
        let right = Rect { x: 3840, y: 0, w: 2560, h: 1440 };
        let right_work = Rect { x: 3840, y: 0, w: 2560, h: 1392 };
        let (rect, _) = bar_rect(right, right_work, 1.0, BarPlace::AboveTaskbar, Some(spot));
        assert_eq!((rect.x, rect.w), (3840, 2560));
    }

    #[test]
    fn a_narrower_strip_keeps_its_width() {
        let screen = Rect { x: 0, y: 0, w: 3840, h: 2160 };
        let work = Rect { x: 0, y: 0, w: 3840, h: 2088 };
        let spot = super::bar_spot_for(BarPlace::AboveTaskbar, screen, work, 400, 1800);
        assert_eq!((spot.offset, spot.width), (400, 1800));
        let on_taskbar = super::bar_spot_for(BarPlace::OnTaskbar, screen, work, 0, 3840);
        assert_eq!(on_taskbar.width, 3840);
    }

    use super::*;

    fn screen() -> Rect {
        Rect { x: 10, y: 20, w: 1000, h: 800 }
    }

    #[test]
    fn corners_honor_the_margin() {
        let work = screen();
        assert_eq!(dock_position(work, 300, 200, 12, Dock::TopLeft), (22, 32));
        assert_eq!(dock_position(work, 300, 200, 12, Dock::TopRight), (698, 32));
        assert_eq!(dock_position(work, 300, 200, 12, Dock::BottomLeft), (22, 608));
        assert_eq!(
            dock_position(work, 300, 200, 12, Dock::BottomRight),
            (698, 608)
        );
    }

    #[test]
    fn a_negative_margin_hides_the_invisible_border_past_the_edge() {
        let work = screen();
        assert_eq!(dock_position(work, 300, 200, -8, Dock::TopLeft), (2, 12));
        assert_eq!(dock_position(work, 300, 200, -8, Dock::BottomRight), (718, 628));
    }

    #[test]
    fn a_window_larger_than_the_work_area_stays_at_the_origin() {
        let work = screen();
        assert_eq!(dock_position(work, 5000, 5000, 12, Dock::BottomRight), (10, 20));
    }

    fn monitor() -> Rect {
        Rect { x: 0, y: 0, w: 1920, h: 1080 }
    }

    fn work_above_taskbar() -> Rect {
        Rect { x: 0, y: 0, w: 1920, h: 1032 }
    }

    #[test]
    fn the_bar_sits_on_the_taskbar_left_of_the_icons() {
        let (rect, place) = bar_rect(monitor(), work_above_taskbar(), 1.0, BarPlace::OnTaskbar, None);
        assert_eq!(place, BarPlace::OnTaskbar);
        assert_eq!(rect, Rect { x: 176, y: 1032, w: 554, h: 48 });
    }

    #[test]
    fn the_taskbar_bar_scales_with_the_monitor() {
        let monitor = Rect { x: 0, y: 0, w: 3840, h: 2160 };
        let work = Rect { x: 0, y: 0, w: 3840, h: 2064 };
        let (rect, _) = bar_rect(monitor, work, 2.0, BarPlace::OnTaskbar, None);
        assert_eq!(rect, Rect { x: 352, y: 2064, w: 1108, h: 96 });
    }

    #[test]
    fn without_a_bottom_taskbar_the_bar_goes_above_the_bottom_edge() {
        // Auto-hidden taskbar: the work area is the whole monitor.
        let (rect, place) = bar_rect(monitor(), monitor(), 1.0, BarPlace::OnTaskbar, None);
        assert_eq!(place, BarPlace::AboveTaskbar);
        assert_eq!(rect, Rect { x: 0, y: 1048, w: 1920, h: 32 });
        // Taskbar on the left edge.
        let work = Rect { x: 60, y: 0, w: 1860, h: 1080 };
        let (rect, place) = bar_rect(monitor(), work, 1.0, BarPlace::OnTaskbar, None);
        assert_eq!(place, BarPlace::AboveTaskbar);
        assert_eq!(rect, Rect { x: 60, y: 1048, w: 1860, h: 32 });
    }

    #[test]
    fn the_strip_spans_the_work_area_above_the_taskbar() {
        let (rect, place) = bar_rect(monitor(), work_above_taskbar(), 1.0, BarPlace::AboveTaskbar, None);
        assert_eq!(place, BarPlace::AboveTaskbar);
        assert_eq!(rect, Rect { x: 0, y: 1000, w: 1920, h: 32 });
    }

    #[test]
    fn a_saved_spot_is_kept_inside_the_area() {
        let spot = BarSpot { offset: 1800, width: 400 };
        let (rect, _) = bar_rect(monitor(), work_above_taskbar(), 1.0, BarPlace::OnTaskbar, Some(spot));
        assert_eq!(rect, Rect { x: 1520, y: 1032, w: 400, h: 48 });
        let tiny = BarSpot { offset: 300, width: 20 };
        let (rect, _) = bar_rect(monitor(), work_above_taskbar(), 1.0, BarPlace::AboveTaskbar, Some(tiny));
        assert_eq!(rect, Rect { x: 300, y: 1000, w: 160, h: 32 });
    }

    #[test]
    fn a_second_monitor_uses_its_own_origin() {
        let monitor = Rect { x: -1920, y: 0, w: 1920, h: 1080 };
        let work = Rect { x: -1920, y: 0, w: 1920, h: 1032 };
        let spot = BarSpot { offset: 200, width: 500 };
        let (rect, _) = bar_rect(monitor, work, 1.0, BarPlace::OnTaskbar, Some(spot));
        assert_eq!(rect, Rect { x: -1720, y: 1032, w: 500, h: 48 });
    }

    #[test]
    fn bar_places_round_trip() {
        for place in [BarPlace::OnTaskbar, BarPlace::AboveTaskbar] {
            assert_eq!(BarPlace::parse(place.key()), place);
        }
        assert_eq!(BarPlace::parse("nonsense"), BarPlace::OnTaskbar);
    }

    #[test]
    fn fit_height_keeps_the_docked_edge() {
        let work = screen();
        // Bottom corner: the bottom edge stays where it was.
        assert_eq!(fit_height(work, 500, 300, 200, 72, 0, Dock::BottomRight), (600, 200));
        assert_eq!(fit_height(work, 600, 200, 300, 72, 0, Dock::BottomLeft), (500, 300));
        // Top corner: the top edge stays.
        assert_eq!(fit_height(work, 40, 300, 200, 72, 0, Dock::TopLeft), (40, 200));
    }

    #[test]
    fn fit_height_free_window_grows_away_from_its_edge() {
        let work = screen();
        // Upper half: keeps the top.
        assert_eq!(fit_height(work, 60, 200, 260, 72, 0, Dock::Free), (60, 260));
        // Lower half: keeps the bottom.
        assert_eq!(fit_height(work, 560, 200, 260, 72, 0, Dock::Free), (500, 260));
    }

    #[test]
    fn fit_height_stays_on_the_screen() {
        let work = screen();
        // Taller than the work area: as tall as it, plus the invisible border.
        assert_eq!(fit_height(work, 100, 300, 5000, 72, 8, Dock::TopRight), (12, 816));
        // Never below the minimum.
        assert_eq!(fit_height(work, 100, 300, 10, 72, 0, Dock::TopRight), (100, 72));
        // A top-docked window that would grow past the bottom moves up.
        assert_eq!(fit_height(work, 700, 100, 300, 72, 0, Dock::TopLeft), (520, 300));
    }

    #[test]
    fn the_strip_band_starts_at_the_monitor_bottom_and_settles_above_the_taskbar() {
        let monitor = Rect { x: -1920, y: 0, w: 1920, h: 1080 };
        assert_eq!(strip_band(monitor, 32), Rect { x: -1920, y: 1048, w: 1920, h: 32 });
        // The shell moved the band's bottom above a 48 px taskbar and squeezed its top.
        let queried = Rect { x: -1920, y: 1048, w: 1920, h: -16 };
        assert_eq!(settle_band(queried, 32), Rect { x: -1920, y: 1000, w: 1920, h: 32 });
    }
}
