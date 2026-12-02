//! Where typed text appeared (T51): two small grey pictures of the screen, one from before the
//! typing and one from after it, compared. The box around what changed is where the text went, so
//! the live camera films the line being typed rather than guessing it from where the pointer was.
//! What is not the text is left out: the pointer (drawn in the video, hidden by macOS once typing
//! starts), the menu bar's clock, and the few stray pixels a video encoder changes. Pure.

use crate::camera::Area;

/// How much a pixel's grey must change to count, of 255: above an encoder's noise on a still
/// screen, below the contrast of text on its background.
const THRESHOLD: u8 = 28;
/// The share of the height at the top that is never typing: macOS's menu bar and its clock.
const MENU_BAR: f64 = 0.04;
/// How many changed pixels a row or a column needs before it counts.
const MIN_RUN: usize = 2;

/// A grey picture: `width`×`height` bytes, row after row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Luma {
    /// Pixels across.
    pub width: usize,
    /// Pixels down.
    pub height: usize,
    /// One grey byte a pixel.
    pub px: Vec<u8>,
}

impl Luma {
    fn at(&self, x: usize, y: usize) -> Option<u8> {
        self.px.get(y * self.width + x).copied()
    }
}

/// The box around what changed from `before` to `after`, in their pixels, leaving out a circle of
/// `radius` around `pointer` and the menu bar; none when nothing did or the pictures differ in
/// size.
#[must_use]
pub fn changed(
    before: &Luma,
    after: &Luma,
    pointer: Option<(f64, f64)>,
    radius: f64,
) -> Option<Area> {
    if before.width != after.width || before.height != after.height || before.width == 0 {
        return None;
    }
    let (w, h) = (before.width, before.height);
    #[expect(
        clippy::cast_precision_loss,
        reason = "a picture's height, far below 2^52"
    )]
    let menu = (h as f64 * MENU_BAR).ceil();
    let mut rows = vec![0usize; h];
    let mut cols = vec![0usize; w];
    for y in 0..h {
        #[expect(clippy::cast_precision_loss, reason = "a row, far below 2^52")]
        let fy = y as f64;
        if fy < menu {
            continue;
        }
        for x in 0..w {
            #[expect(clippy::cast_precision_loss, reason = "a column, far below 2^52")]
            let fx = x as f64;
            if pointer.is_some_and(|p| (fx - p.0).hypot(fy - p.1) <= radius) {
                continue;
            }
            let (Some(a), Some(b)) = (before.at(x, y), after.at(x, y)) else {
                continue;
            };
            if a.abs_diff(b) > THRESHOLD {
                if let Some(r) = rows.get_mut(y) {
                    *r += 1;
                }
                if let Some(c) = cols.get_mut(x) {
                    *c += 1;
                }
            }
        }
    }
    let span = |counts: &[usize]| {
        let first = counts.iter().position(|&n| n >= MIN_RUN)?;
        let last = counts.iter().rposition(|&n| n >= MIN_RUN)?;
        Some((first, last))
    };
    let ((x0, x1), (y0, y1)) = (span(&cols)?, span(&rows)?);
    #[expect(
        clippy::cast_precision_loss,
        reason = "pixel positions, far below 2^52"
    )]
    Some(Area {
        x0: x0 as f64,
        y0: y0 as f64,
        x1: (x1 + 1) as f64,
        y1: (y1 + 1) as f64,
    })
}

#[cfg(test)]
#[path = "typed_area_tests.rs"]
mod tests;
