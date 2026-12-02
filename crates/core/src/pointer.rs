//! Pointer input as RFB pointer events (docs/CONTRACT.md T10, T14, T15): clicks, wheel notches
//! (buttons 4 to 7) and drags, all at screen pixels.

/// One pointer event: the buttons held and where.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PointerEvent {
    /// The button mask: bit 0 left, 1 middle, 2 right, 3 to 6 the wheel.
    pub mask: u8,
    /// Screen x.
    pub x: u16,
    /// Screen y.
    pub y: u16,
}

/// A mouse button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// The left button.
    Left,
    /// The middle button.
    Middle,
    /// The right button.
    Right,
}

impl Button {
    /// Reads `left`, `right` or `middle`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "left" => Some(Self::Left),
            "middle" => Some(Self::Middle),
            "right" => Some(Self::Right),
            _ => None,
        }
    }

    const fn mask(self) -> u8 {
        match self {
            Self::Left => 1,
            Self::Middle => 2,
            Self::Right => 4,
        }
    }
}

const WHEEL_UP: u8 = 8;
const WHEEL_DOWN: u8 = 16;
const WHEEL_LEFT: u8 = 32;
const WHEEL_RIGHT: u8 = 64;
/// Moves between a drag's ends, so the guest sees motion with the button held.
const DRAG_STEPS: i32 = 8;

/// Move to the point, then press and release `button`, twice for a double click.
#[must_use]
pub fn click(x: u16, y: u16, button: Button, double: bool) -> Vec<PointerEvent> {
    let mut out = vec![PointerEvent { mask: 0, x, y }];
    for _ in 0..if double { 2 } else { 1 } {
        out.push(PointerEvent {
            mask: button.mask(),
            x,
            y,
        });
        out.push(PointerEvent { mask: 0, x, y });
    }
    out
}

/// `dy` notches down (negative: up) and `dx` right (negative: left) at the point.
#[must_use]
pub fn scroll(x: u16, y: u16, dy: i32, dx: i32) -> Vec<PointerEvent> {
    let mut out = vec![PointerEvent { mask: 0, x, y }];
    let mut notches = |count: i32, positive: u8, negative: u8| {
        let bit = if count >= 0 { positive } else { negative };
        for _ in 0..count.unsigned_abs() {
            out.push(PointerEvent { mask: bit, x, y });
            out.push(PointerEvent { mask: 0, x, y });
        }
    };
    notches(dy, WHEEL_DOWN, WHEEL_UP);
    notches(dx, WHEEL_RIGHT, WHEEL_LEFT);
    out
}

/// Press at the first point, move in steps with the left button held, release at the second.
#[must_use]
pub fn drag(from: (u16, u16), to: (u16, u16)) -> Vec<PointerEvent> {
    let (x1, y1) = (i32::from(from.0), i32::from(from.1));
    let (x2, y2) = (i32::from(to.0), i32::from(to.1));
    let mut out = vec![
        PointerEvent {
            mask: 0,
            x: from.0,
            y: from.1,
        },
        PointerEvent {
            mask: 1,
            x: from.0,
            y: from.1,
        },
    ];
    for step in 1..=DRAG_STEPS {
        let x = x1 + (x2 - x1) * step / DRAG_STEPS;
        let y = y1 + (y2 - y1) * step / DRAG_STEPS;
        out.push(PointerEvent {
            mask: 1,
            x: u16::try_from(x).unwrap_or(to.0),
            y: u16::try_from(y).unwrap_or(to.1),
        });
    }
    out.push(PointerEvent {
        mask: 0,
        x: to.0,
        y: to.1,
    });
    out
}

#[cfg(test)]
#[path = "pointer_tests.rs"]
mod tests;
