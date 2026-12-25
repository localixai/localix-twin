//! Touch input of a live screen (docs/CONTRACT.md T68): a mouse's wheel as the finger a touch
//! screen has instead. The finger goes down where the pointer is and moves against the wheel, so
//! what is under the pointer scrolls by just as much; near an edge it lifts and goes on from where
//! it began. It rests, and lifts, when the wheel does.

use crate::view_wire::{Phase, Scroll};

/// Where a drag may begin: nearer to an edge a phone reads its own gestures.
const BEGIN: (f64, f64) = (0.08, 0.92);
/// How far it may go before it lifts and begins again.
const REACH: (f64, f64) = (0.03, 0.97);
/// The most one turn moves the finger, of the screen.
const MOST: f64 = 0.4;

/// A finger's event: its phase and place, 0 to 1 of the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot {
    /// Its phase.
    pub phase: Phase,
    /// Across.
    pub x: f64,
    /// Down.
    pub y: f64,
}

/// The wheel's finger.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wheel {
    /// Where it is while it touches.
    at: Option<(f64, f64)>,
}

/// A place on the picture; one that is no number is its middle.
#[must_use]
pub const fn share(v: f64) -> f64 {
    if v.is_nan() { 0.5 } else { v.clamp(0.0, 1.0) }
}

const fn step(v: f64) -> f64 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(-MOST, MOST)
    }
}

impl Wheel {
    /// The finger's events for one turn of the wheel.
    pub fn turn(&mut self, s: Scroll) -> Vec<Dot> {
        let (dx, dy) = (step(s.dx), step(s.dy));
        if dx == 0.0 && dy == 0.0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        let dot = |phase, (x, y)| Dot { phase, x, y };
        let begin = |v: f64| share(v).clamp(BEGIN.0, BEGIN.1);
        let start = (begin(s.x), begin(s.y));
        let within = |v: f64| (REACH.0..=REACH.1).contains(&v);
        let mut from = self.at.unwrap_or_else(|| {
            out.push(dot(Phase::Down, start));
            start
        });
        if !(within(from.0 - dx) && within(from.1 - dy)) && from != start {
            out.push(dot(Phase::Up, from));
            out.push(dot(Phase::Down, start));
            from = start;
        }
        let reach = |v: f64| v.clamp(REACH.0, REACH.1);
        let to = (reach(from.0 - dx), reach(from.1 - dy));
        out.push(dot(Phase::Move, to));
        self.at = Some(to);
        out
    }

    /// Whether its finger touches.
    #[must_use]
    pub const fn touches(&self) -> bool {
        self.at.is_some()
    }

    /// The wheel rests: the finger lifts, if it touches.
    pub fn rest(&mut self) -> Option<Dot> {
        self.at.take().map(|(x, y)| Dot {
            phase: Phase::Up,
            x,
            y,
        })
    }
}

#[cfg(test)]
#[path = "view_touch_tests.rs"]
mod tests;
