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

#[cfg(test)]
mod tests {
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
}
