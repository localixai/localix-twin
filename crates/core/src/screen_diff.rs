//! What changed between two frames of a screen twin serves itself (docs/CONTRACT.md T60): its
//! source's RGB888 turned into the screen protocol's pixels (`pixels::WANTED`), and the 64x64
//! tiles that differ, runs of neighbours in a row joined, so a still screen sends nothing and a
//! blinking caret sends one small rectangle.

use crate::pixels::BYTES;
use crate::rfb_server::Rect;

/// The side of a tile.
pub const TILE: usize = 64;

/// RGB888 rows as `WANTED` pixels: blue, green, red, then a zero byte.
#[must_use]
pub fn to_wanted(rgb: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(rgb.len() / 3 * BYTES);
    for &[r, g, b] in rgb.as_chunks::<3>().0 {
        out.extend_from_slice(&[b, g, r, 0]);
    }
    out
}

/// The wanted pixels of a `width` by `height` picture of BGRA rows `stride` bytes apart: the
/// same bytes, the padding at each row's end left out and the unused byte zero.
#[must_use]
pub fn from_bgra(bgra: &[u8], width: usize, height: usize, stride: usize) -> Vec<u8> {
    let row = width * BYTES;
    let mut out = Vec::with_capacity(row * height);
    for y in 0..height {
        let at = y * stride;
        let Some(line) = bgra.get(at..at + row) else {
            break;
        };
        for &[b, g, r, _] in line.as_chunks::<4>().0 {
            out.extend_from_slice(&[b, g, r, 0]);
        }
    }
    out
}

/// The share of the screen's height, at its top and at its bottom, that `dark_edges` reads.
const EDGE: usize = 10;

/// The brightest channel a dark pixel may have.
const DARK: u8 = 48;

/// Whether the top and bottom tenths of a frame (packed by `from_bgra` or `to_wanted`) are all
/// dark: a phone's boot logo, black but for a mark in the middle. A home screen has the status
/// bar's clock at the top and the dock at the bottom, light on any wallpaper.
#[must_use]
pub fn dark_edges(frame: &[u8], width: usize, height: usize) -> bool {
    let row = width * BYTES;
    let band = height.div_ceil(EDGE);
    let rows = (0..band).chain(height.saturating_sub(band)..height);
    rows.filter_map(|y| frame.get(y * row..(y + 1) * row))
        .flat_map(|line| line.as_chunks::<4>().0)
        .all(|&[b, g, r, _]| b.max(g).max(r) <= DARK)
}

fn tile_differs(old: &[u8], new: &[u8], width: usize, (tx, ty): (usize, usize), h: usize) -> bool {
    let stride = width * BYTES;
    let x0 = tx * TILE * BYTES;
    let x1 = ((tx + 1) * TILE).min(width) * BYTES;
    (ty * TILE..(ty * TILE + TILE).min(h)).any(|y| {
        let at = y * stride;
        old.get(at + x0..at + x1) != new.get(at + x0..at + x1)
    })
}

fn side(v: usize) -> u16 {
    u16::try_from(v).unwrap_or(u16::MAX)
}

/// The rectangles in which `new` differs from `old`, both `width` by `height` in `WANTED`'s
/// format; the whole screen when their lengths differ.
#[must_use]
pub fn changed(old: &[u8], new: &[u8], width: usize, height: usize) -> Vec<Rect> {
    let whole = Rect {
        x: 0,
        y: 0,
        w: side(width),
        h: side(height),
    };
    if old.len() != new.len() || new.len() != width * height * BYTES {
        return vec![whole];
    }
    let (cols, rows) = (width.div_ceil(TILE), height.div_ceil(TILE));
    let mut out = Vec::new();
    for ty in 0..rows {
        let mut run: Option<usize> = None;
        for tx in 0..=cols {
            let dirty = tx < cols && tile_differs(old, new, width, (tx, ty), height);
            match (dirty, run) {
                (true, None) => run = Some(tx),
                (false, Some(start)) => {
                    let (x, y) = (start * TILE, ty * TILE);
                    out.push(Rect {
                        x: side(x),
                        y: side(y),
                        w: side((tx * TILE).min(width) - x),
                        h: side((y + TILE).min(height) - y),
                    });
                    run = None;
                }
                (true, Some(_)) | (false, None) => {}
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "screen_diff_tests.rs"]
mod tests;
