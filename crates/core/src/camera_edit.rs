//! Which parts of a recording a film keeps (T51): all of it, or only a range of it, and, unless the
//! pauses are kept, without the dead time. Dead time is a stretch where nothing is done and the
//! screen stands still (an agent thinking, a wait that was longer than it had to be); each is cut
//! down to a short breath, so the film keeps its rhythm. Since the screen does not move there, the
//! frames either side of a cut are the same picture, and the camera, decided on the film's own
//! time, moves on smoothly across it. Pure.

use crate::camera::Act;
use crate::typed_area::Luma;

/// Nothing counts as dead this long before an act: the screen is shown settled before it.
const BEFORE_MS: f64 = 500.0;
/// Nor this long after one: what it did is seen to happen.
const AFTER_MS: f64 = 700.0;
/// A dead stretch shorter than this is a pause of the action, and stays.
const MIN_DEAD_MS: f64 = 1200.0;
/// What a dead stretch in the middle is cut down to.
const BREATH_MS: f64 = 450.0;
/// What one at the very start is cut down to: the screen seen before anything happens.
const START_MS: f64 = 700.0;
/// What one at the very end is cut down to: the result held a moment.
const END_MS: f64 = 1200.0;
/// How much a pixel's grey must change between samples to count as the screen moving.
const THRESHOLD: u8 = 28;
/// The share of pixels that may change while the screen still counts as still: a caret blinking.
const STILL_SHARE: f64 = 0.0004;
/// The share of the height at the top that is left out: macOS's menu bar and its clock.
const MENU_BAR: f64 = 0.04;

/// Whether the screen stood still from `a` to `b`, two samples of it.
#[must_use]
pub fn still(a: &Luma, b: &Luma) -> bool {
    if a.width != b.width || a.height != b.height || a.px.len() != b.px.len() {
        return false;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "a row count, far below 2^52"
    )]
    let skip = ((a.height as f64) * MENU_BAR).ceil() as usize * a.width;
    let moved =
        a.px.iter()
            .zip(&b.px)
            .skip(skip)
            .filter(|(p, q)| p.abs_diff(**q) > THRESHOLD)
            .count();
    #[expect(clippy::cast_precision_loss, reason = "pixel counts, far below 2^52")]
    let share = moved as f64 / (a.px.len().saturating_sub(skip).max(1)) as f64;
    share <= STILL_SHARE
}

/// The parts of a recording a film keeps, in ms of the recording, in order and apart.
#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    keep: Vec<(f64, f64)>,
}

impl Edit {
    /// The parts kept.
    #[must_use]
    pub fn keep(&self) -> &[(f64, f64)] {
        &self.keep
    }

    /// The film's length in ms.
    #[must_use]
    pub fn ms(&self) -> f64 {
        self.keep.iter().map(|k| k.1 - k.0).sum()
    }

    /// Where `t`, in ms of the recording, falls in the film; a time cut out falls where the cut
    /// is, one before the film starts at its start.
    #[must_use]
    pub fn map(&self, t: f64) -> f64 {
        let mut out = 0.0;
        for &(a, b) in &self.keep {
            if t < a {
                return out;
            }
            if t <= b {
                return out + (t - a);
            }
            out += b - a;
        }
        out
    }

    /// The acts on the film's time.
    #[must_use]
    pub fn acts(&self, acts: &[Act]) -> Vec<Act> {
        acts.iter()
            .map(|a| match *a {
                Act::Point { t, x, y } => Act::Point {
                    t: self.map(t),
                    x,
                    y,
                },
                Act::Press { t, x, y } => Act::Press {
                    t: self.map(t),
                    x,
                    y,
                },
                Act::Type { t, until, area } => Act::Type {
                    t: self.map(t),
                    until: self.map(until),
                    area,
                },
            })
            .collect()
    }
}

/// The edit of a recording `ms` long: `range` of it (all when none), and with `still` — whether
/// the screen stood still over each `step` ms from the start — its dead stretches cut down.
#[must_use]
pub fn plan(
    acts: &[Act],
    ms: f64,
    range: Option<(f64, f64)>,
    still: Option<(&[bool], f64)>,
) -> Edit {
    let (from, to) = range.map_or((0.0, ms), |(a, b)| (a.max(0.0), b.min(ms)));
    if to <= from {
        return Edit { keep: Vec::new() };
    }
    let Some((still, step)) = still.filter(|s| s.1 > 0.0) else {
        return Edit {
            keep: vec![(from, to)],
        };
    };
    let busy: Vec<(f64, f64)> = acts
        .iter()
        .map(|a| match *a {
            Act::Type { t, until, .. } => (t - BEFORE_MS, until.max(t) + AFTER_MS),
            Act::Point { t, .. } | Act::Press { t, .. } => (t - BEFORE_MS, t + AFTER_MS),
        })
        .collect();
    let dead_at = |i: usize| {
        #[expect(clippy::cast_precision_loss, reason = "a sample index, far below 2^52")]
        let (a, b) = (i as f64 * step, (i + 1) as f64 * step);
        still.get(i).copied().unwrap_or(false)
            && a >= from
            && b <= to
            && !busy.iter().any(|s| s.0 < b && s.1 > a)
    };
    let mut keep = Vec::new();
    let mut at = from;
    let mut i = 0;
    while i < still.len() {
        if !dead_at(i) {
            i += 1;
            continue;
        }
        let first = i;
        while i < still.len() && dead_at(i) {
            i += 1;
        }
        #[expect(clippy::cast_precision_loss, reason = "sample indices, far below 2^52")]
        let (a, b) = (first as f64 * step, i as f64 * step);
        if b - a < MIN_DEAD_MS {
            continue;
        }
        let (start, end) = (a - from < step, to - b < step);
        let (cut_from, cut_to) = match (start, end) {
            (true, true) => (a + START_MS, (b - END_MS).max(a + START_MS)),
            (true, false) => (a, b - START_MS),
            (false, true) => (a + END_MS, b),
            (false, false) => (a + BREATH_MS / 2.0, b - BREATH_MS / 2.0),
        };
        if cut_to > cut_from {
            if cut_from > at {
                keep.push((at, cut_from));
            }
            at = cut_to;
        }
    }
    if to > at {
        keep.push((at, to));
    }
    Edit { keep }
}

#[cfg(test)]
#[path = "camera_edit_tests.rs"]
mod tests;
