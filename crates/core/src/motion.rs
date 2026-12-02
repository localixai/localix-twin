//! A pointer's glide (docs/CONTRACT.md T46): the events that carry it from one point to another
//! along a straight line, eased in and out, one step a display frame, each with the time it is
//! due. The adapters send them on that schedule; this only says where and when.

use crate::pointer::PointerEvent;

/// A glide's step: a display frame at 60 Hz.
pub const FRAME_MS: f64 = 1000.0 / 60.0;
/// The longest glide, so a typo cannot hold the pointer for an hour.
pub const MAX_MS: u32 = 60_000;

/// An event and the milliseconds after the glide's start it is due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timed<T> {
    /// When, from the start.
    pub at_ms: u32,
    /// What.
    pub event: T,
}

/// Cubic ease in and out over `t` in `0..=1`: slow off the mark, fast in the middle, slow to stop.
#[must_use]
pub fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        let u = (-2.0f64).mul_add(t, 2.0);
        1.0 - u * u * u / 2.0
    }
}

fn lerp(a: u16, b: u16, e: f64) -> u16 {
    let v = (f64::from(b) - f64::from(a))
        .mul_add(e, f64::from(a))
        .round();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to u16's range just before"
    )]
    let out = v.clamp(0.0, f64::from(u16::MAX)) as u16;
    out
}

fn steps_for(ms: u32) -> u32 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "ms is at most MAX_MS, so the count is small and positive"
    )]
    let n = (f64::from(ms.min(MAX_MS)) / FRAME_MS).round() as u32;
    n.max(1)
}

/// The events of a glide from `from` to `to` over `ms`, with `mask` held all the way. The last
/// event is exactly at `to` and due at `ms`; a zero `ms` is one event at once.
#[must_use]
pub fn glide(from: (u16, u16), to: (u16, u16), ms: u32, mask: u8) -> Vec<Timed<PointerEvent>> {
    let ms = ms.min(MAX_MS);
    if ms == 0 {
        let event = PointerEvent {
            mask,
            x: to.0,
            y: to.1,
        };
        return vec![Timed { at_ms: 0, event }];
    }
    let n = steps_for(ms);
    (1..=n)
        .map(|i| {
            let t = f64::from(i) / f64::from(n);
            let e = ease(t);
            let at = (f64::from(ms) * t).round();
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "at is between 0 and ms, a u32"
            )]
            let at_ms = at as u32;
            let (x, y) = if i == n {
                to
            } else {
                (lerp(from.0, to.0, e), lerp(from.1, to.1, e))
            };
            Timed {
                at_ms,
                event: PointerEvent { mask, x, y },
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "motion_tests.rs"]
mod tests;
