//! Screen geometry and the drag-threshold rules from GrokSnip.ahk.
//!
//! A mouse-button trigger does not count as a drag until the pointer moves at
//! least `drag_threshold_px` (default 8) in either axis. A modifier drag (Caps
//! Lock + left button) draws immediately. Esc cancels. A box smaller than
//! `min_snip_px` on either side is discarded. Once a drag has started, a
//! too-small box does not fall back to a normal click: the press was already
//! swallowed.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Chebyshev distance, matching `Max(Abs(dx), Abs(dy))` in the AutoHotkey script.
pub fn movement_reaches_threshold(origin: Point, current: Point, threshold: i32) -> bool {
    let dx = (current.x - origin.x).abs();
    let dy = (current.y - origin.y).abs();
    dx.max(dy) >= threshold
}

/// Normalise two corners into a top-left rectangle. Width and height are at least 1.
pub fn selection_rect(origin: Point, current: Point) -> Rect {
    let x = origin.x.min(current.x);
    let y = origin.y.min(current.y);
    let width = (current.x - origin.x).abs().max(1);
    let height = (current.y - origin.y).abs().max(1);
    Rect {
        x,
        y,
        width,
        height,
    }
}

pub fn is_too_small(rect: Rect, min_px: i32) -> bool {
    rect.width < min_px || rect.height < min_px
}

/// Where to click in the chat window.
///
/// `client_*` is the client area in screen pixels, the same values
/// `WinGetClientPos` returns. The point is the horizontal centre, and
/// `min(margin, height / 8)` pixels above the bottom edge.
pub fn chat_click_point(
    client_x: i32,
    client_y: i32,
    client_w: i32,
    client_h: i32,
    margin_px: i32,
) -> Point {
    let inset = margin_px.min(client_h / 8);
    Point {
        x: client_x + client_w / 2,
        y: client_y + client_h - inset,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left = 1,
    Middle = 2,
    Right = 3,
}

impl MouseButton {
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "left" | "lbutton" | "button1" => Some(Self::Left),
            "middle" | "mbutton" | "button2" | "wheel" => Some(Self::Middle),
            "right" | "rbutton" | "button3" => Some(Self::Right),
            _ => None,
        }
    }
}

/// Outcome of releasing the trigger button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragFinish {
    /// Esc was pressed. The click is not replayed.
    Cancelled,
    /// The pointer never crossed the threshold. Replay a normal click.
    PassThroughClick,
    /// The box was drawn but is smaller than `min_snip_px`. Do not replay.
    TooSmall,
    /// Capture this rectangle.
    Snip(Rect),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DragSession {
    pub origin: Point,
    pub current: Point,
    /// Mouse-button mode waits for the threshold before it counts as a drag.
    /// Modifier mode (Caps Lock + left button) counts as a drag immediately.
    pub mouse_mode: bool,
    pub dragged: bool,
    pub cancelled: bool,
    pub button: MouseButton,
}

impl DragSession {
    pub fn begin(origin: Point, mouse_mode: bool, button: MouseButton) -> Self {
        Self {
            origin,
            current: origin,
            mouse_mode,
            dragged: !mouse_mode,
            cancelled: false,
            button,
        }
    }

    pub fn pointer_moved(&mut self, current: Point, threshold: i32) {
        self.current = current;
        if !self.dragged && movement_reaches_threshold(self.origin, current, threshold) {
            self.dragged = true;
        }
    }

    pub fn cancel(&mut self) {
        self.cancelled = true;
    }

    pub fn shows_overlay(&self) -> bool {
        self.dragged && !self.cancelled
    }

    pub fn rect(&self) -> Rect {
        selection_rect(self.origin, self.current)
    }

    pub fn finish(&self, min_px: i32) -> DragFinish {
        if self.cancelled {
            return DragFinish::Cancelled;
        }
        if !self.dragged {
            return DragFinish::PassThroughClick;
        }
        let rect = self.rect();
        if is_too_small(rect, min_px) {
            DragFinish::TooSmall
        } else {
            DragFinish::Snip(rect)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: i32, y: i32) -> Point {
        Point { x, y }
    }

    #[test]
    fn threshold_is_max_axis_at_least_8() {
        let origin = p(100, 200);
        assert!(!movement_reaches_threshold(origin, p(107, 200), 8));
        assert!(!movement_reaches_threshold(origin, p(100, 193), 8));
        assert!(!movement_reaches_threshold(origin, p(107, 207), 8));
        assert!(movement_reaches_threshold(origin, p(108, 200), 8));
        assert!(movement_reaches_threshold(origin, p(100, 192), 8));
        assert!(movement_reaches_threshold(origin, p(92, 200), 8));
        assert!(movement_reaches_threshold(origin, p(100, 208), 8));
    }

    #[test]
    fn selection_rect_normalises_and_is_at_least_one_pixel() {
        assert_eq!(
            selection_rect(p(10, 30), p(4, 50)),
            Rect {
                x: 4,
                y: 30,
                width: 6,
                height: 20
            }
        );
        assert_eq!(
            selection_rect(p(5, 5), p(5, 5)),
            Rect {
                x: 5,
                y: 5,
                width: 1,
                height: 1
            }
        );
    }

    #[test]
    fn mouse_mode_passes_a_short_click_through() {
        let mut drag = DragSession::begin(p(0, 0), true, MouseButton::Middle);
        assert!(!drag.shows_overlay());
        drag.pointer_moved(p(7, 0), 8);
        assert!(!drag.dragged);
        assert_eq!(drag.finish(5), DragFinish::PassThroughClick);
    }

    #[test]
    fn mouse_mode_drags_at_8px_and_snips() {
        let mut drag = DragSession::begin(p(10, 10), true, MouseButton::Middle);
        drag.pointer_moved(p(40, 30), 8);
        assert!(drag.shows_overlay());
        assert_eq!(
            drag.finish(5),
            DragFinish::Snip(Rect {
                x: 10,
                y: 10,
                width: 30,
                height: 20
            })
        );
        // Past the drag threshold, but shorter than min_snip_px on one side.
        // The press stays swallowed: this is not turned back into a click.
        let mut thin = DragSession::begin(p(10, 10), true, MouseButton::Middle);
        thin.pointer_moved(p(18, 12), 8);
        assert_eq!(thin.finish(5), DragFinish::TooSmall);
    }

    #[test]
    fn escape_cancels_even_after_a_drag() {
        let mut drag = DragSession::begin(p(0, 0), true, MouseButton::Middle);
        drag.pointer_moved(p(40, 40), 8);
        drag.cancel();
        assert!(!drag.shows_overlay());
        assert_eq!(drag.finish(5), DragFinish::Cancelled);
    }

    #[test]
    fn modifier_mode_draws_immediately_and_does_not_pass_clicks() {
        let drag = DragSession::begin(p(0, 0), false, MouseButton::Left);
        assert!(drag.dragged);
        assert!(drag.shows_overlay());
        // No movement: 1x1 box, discarded, not a click.
        assert_eq!(drag.finish(5), DragFinish::TooSmall);
        let mut drag = DragSession::begin(p(0, 0), false, MouseButton::Left);
        drag.pointer_moved(p(20, 15), 8);
        assert_eq!(
            drag.finish(5),
            DragFinish::Snip(Rect {
                x: 0,
                y: 0,
                width: 20,
                height: 15
            })
        );
    }

    #[test]
    fn chat_click_matches_autohotkey_integer_math() {
        // cx + cw//2, cy + ch - Min(60, ch//8)
        assert_eq!(chat_click_point(100, 200, 800, 600, 60), p(500, 740));
        // Short window: 40//8 = 5, which is less than 60.
        assert_eq!(chat_click_point(0, 0, 100, 40, 60), p(50, 35));
        // Odd width uses integer division.
        assert_eq!(chat_click_point(0, 0, 101, 80, 60), p(50, 70));
    }

    #[test]
    fn mouse_button_names() {
        assert_eq!(MouseButton::parse("MButton"), Some(MouseButton::Middle));
        assert_eq!(MouseButton::parse("left"), Some(MouseButton::Left));
        assert_eq!(MouseButton::parse("none"), None);
    }
}
