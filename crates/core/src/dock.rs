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
}
