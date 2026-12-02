//! Shots (T51): presses close in time and place that one crop can hold together are filmed as one,
//! the camera still on their middle, so clicking through a calculator's keys or a form's fields
//! does not swing it from key to key. The whole recording is known before filming, so each shot is
//! decided from its every act at once. Pure.

use crate::camera::Act;

/// Two presses further apart in time than this are never one shot.
const GAP_MS: f64 = 2500.0;
/// The room kept around a shot's presses, a share of the crop on each side.
const ROOM: f64 = 0.15;

/// Where an act is done, when it is done at one place: a press at its point, typing whose text was
/// not found at the press or pointer place before it (`at`).
fn place(acts: &[Act], i: usize, at: impl Fn(f64) -> Option<(f64, f64)>) -> Option<(f64, f64)> {
    match acts.get(i)? {
        Act::Press { x, y, .. } => Some((*x, *y)),
        Act::Type { t, area: None, .. } => at(*t),
        Act::Type { area: Some(_), .. } | Act::Point { .. } => None,
    }
}

/// For each act, the middle of the shot it belongs to, for a crop of `crop` (video pixels); none
/// for acts that are not done at one place. `at(t)` is where the pointer was at `t`.
#[must_use]
pub fn centers(
    acts: &[Act],
    crop: (f64, f64),
    at: impl Fn(f64) -> Option<(f64, f64)>,
) -> Vec<Option<(f64, f64)>> {
    let (rw, rh) = (crop.0 * (1.0 - 2.0 * ROOM), crop.1 * (1.0 - 2.0 * ROOM));
    let mut out = vec![None; acts.len()];
    // The shot being gathered: its members, its box, its last time.
    let mut members: Vec<usize> = Vec::new();
    let mut bbox = (0.0, 0.0, 0.0, 0.0);
    let mut last = f64::NEG_INFINITY;
    let mut close = |members: &mut Vec<usize>, bbox: (f64, f64, f64, f64)| {
        let mid = (f64::midpoint(bbox.0, bbox.2), f64::midpoint(bbox.1, bbox.3));
        for &m in members.iter() {
            if let Some(slot) = out.get_mut(m) {
                *slot = Some(mid);
            }
        }
        members.clear();
    };
    for (i, a) in acts.iter().enumerate() {
        if matches!(a, Act::Type { area: Some(_), .. }) {
            close(&mut members, bbox);
            continue;
        }
        let Some((x, y)) = place(acts, i, &at) else {
            continue;
        };
        let t = a.at();
        let grown = (
            f64::min(bbox.0, x),
            f64::min(bbox.1, y),
            f64::max(bbox.2, x),
            f64::max(bbox.3, y),
        );
        let fits = grown.2 - grown.0 <= rw && grown.3 - grown.1 <= rh;
        if members.is_empty() || t - last > GAP_MS || !fits {
            close(&mut members, bbox);
            bbox = (x, y, x, y);
        } else {
            bbox = grown;
        }
        members.push(i);
        last = t;
    }
    close(&mut members, bbox);
    out
}

#[cfg(test)]
#[path = "camera_shots_tests.rs"]
mod tests;
