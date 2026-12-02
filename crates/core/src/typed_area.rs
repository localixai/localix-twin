//! Where typed text appeared (T51): small grey pictures of the screen from before the typing, a
//! moment into it and after it, compared. The line that grew is where the text went, so the live
//! camera films the line being typed rather than guessing it from where the pointer was.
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

/// Which pixels changed from `before` to `after`, row after row, leaving out a circle of `radius`
/// around `pointer` and the menu bar; none when the pictures differ in size.
fn mask(
    before: &Luma,
    after: &Luma,
    pointer: Option<(f64, f64)>,
    radius: f64,
) -> Option<Vec<bool>> {
    if before.width != after.width || before.height != after.height || before.width == 0 {
        return None;
    }
    let (w, h) = (before.width, before.height);
    #[expect(
        clippy::cast_precision_loss,
        reason = "a picture's height, far below 2^52"
    )]
    let menu = (h as f64 * MENU_BAR).ceil();
    let mut out = vec![false; w * h];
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
            if let (Some(a), Some(b), Some(m)) =
                (before.at(x, y), after.at(x, y), out.get_mut(y * w + x))
            {
                *m = a.abs_diff(b) > THRESHOLD;
            }
        }
    }
    Some(out)
}

/// How many changed pixels each row of `m` has between columns `x0` and `x1`.
fn row_counts(m: &[bool], w: usize, (x0, x1): (usize, usize)) -> Vec<usize> {
    m.chunks(w.max(1))
        .map(|row| {
            row.get(x0..=x1)
                .map_or(0, |r| r.iter().filter(|&&c| c).count())
        })
        .collect()
}

/// How many changed pixels each column of `m` has between rows `y0` and `y1`.
fn col_counts(m: &[bool], w: usize, (y0, y1): (usize, usize)) -> Vec<usize> {
    let mut cols = vec![0usize; w];
    for row in m.chunks(w.max(1)).skip(y0).take(y1.saturating_sub(y0) + 1) {
        for (c, &on) in cols.iter_mut().zip(row) {
            *c += usize::from(on);
        }
    }
    cols
}

/// The runs of counts at least `MIN_RUN`, joined across gaps of at most `gap`, first to last.
fn runs(counts: &[usize], gap: usize) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (i, _) in counts.iter().enumerate().filter(|(_, n)| **n >= MIN_RUN) {
        match out.last_mut() {
            Some(last) if i - last.1 <= gap.saturating_add(1) => last.1 = i,
            Some(_) | None => out.push((i, i)),
        }
    }
    out
}

#[expect(
    clippy::cast_precision_loss,
    reason = "pixel positions, far below 2^52"
)]
fn area((x0, x1): (usize, usize), (y0, y1): (usize, usize)) -> Area {
    Area {
        x0: x0 as f64,
        y0: y0 as f64,
        x1: (x1 + 1) as f64,
        y1: (y1 + 1) as f64,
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
    let m = mask(before, after, pointer, radius)?;
    let w = before.width;
    let (ys, xs) = (
        runs(&row_counts(&m, w, (0, w.saturating_sub(1))), usize::MAX),
        runs(
            &col_counts(&m, w, (0, before.height.saturating_sub(1))),
            usize::MAX,
        ),
    );
    Some(area(*xs.first()?, *ys.first()?))
}

/// Rows of unchanged pixels a line of text may hold between its parts (accents, descenders).
const ROW_GAP: usize = 3;
/// Columns of unchanged pixels between words of one line.
const COL_GAP: usize = 12;

/// The line typed text went into: of what changed from `before` (just before the typing) to
/// `after` (just after it), the topmost band of rows that was still changing after `early` (a
/// moment into the typing), and in it the leftmost run of columns that was. So a title that
/// changes with the first key, a list of results below the line, or an icon far off at its end
/// are left out, and a line or a paragraph that grew is what remains. None when nothing grew.
#[must_use]
pub fn line(
    before: &Luma,
    early: &Luma,
    after: &Luma,
    pointer: Option<(f64, f64)>,
    radius: f64,
) -> Option<Area> {
    let all = mask(before, after, pointer, radius)?;
    let grew = mask(early, after, pointer, radius)?;
    let w = before.width;
    let grows = |xs: (usize, usize), ys: (usize, usize)| {
        row_counts(&grew, w, xs)
            .get(ys.0..=ys.1)
            .is_some_and(|r| r.iter().sum::<usize>() >= MIN_RUN)
    };
    let band = runs(&row_counts(&all, w, (0, w.saturating_sub(1))), ROW_GAP)
        .into_iter()
        .find(|&ys| grows((0, w.saturating_sub(1)), ys))?;
    let cols = runs(&col_counts(&all, w, band), COL_GAP)
        .into_iter()
        .find(|&xs| grows(xs, band))?;
    Some(area(cols, band))
}

#[cfg(test)]
#[path = "typed_area_tests.rs"]
mod tests;
