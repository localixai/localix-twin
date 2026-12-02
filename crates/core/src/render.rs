//! A screenshot's pixels from a frame (docs/CONTRACT.md T9): the region cut, then scaled down by
//! area averaging (each shot pixel is the mean of the screen pixels it covers), as 8-bit RGB.
//! At scale 1 the pixels are the screen's, exactly. Two separable passes with fixed-point
//! weights keep a 2048x1536 shot inside its budget (bench/budgets.json).

use crate::frame::{Frame, to_usize};
use crate::geometry::Shot;
use crate::pixels::BYTES;

/// Fixed-point one: weights of a tap add up to it.
const ONE: u32 = 1 << 12;

/// The shot's pixels, `width * height * 3` bytes of RGB.
#[must_use]
pub fn render(frame: &Frame, shot: &Shot) -> Vec<u8> {
    let r = shot.region;
    if shot.width == r.w && shot.height == r.h {
        return crop(frame, shot);
    }
    let across = taps(r.w, shot.width);
    let down = taps(r.h, shot.height);
    let out_w = to_usize(shot.width);
    let stride = to_usize(frame.width()) * BYTES;
    // Horizontal pass: every row of the region, already narrowed to the shot's width.
    let mut narrow = vec![0u8; to_usize(r.h) * out_w * 3];
    for (row, out_row) in narrow.chunks_exact_mut(out_w * 3).enumerate() {
        let start = (to_usize(r.y) + row) * stride + to_usize(r.x) * BYTES;
        let src = frame
            .pixels()
            .get(start..start + to_usize(r.w) * BYTES)
            .unwrap_or_default();
        let (src, _) = src.as_chunks::<BYTES>();
        for (px, tap) in out_row.as_chunks_mut::<3>().0.iter_mut().zip(&across) {
            let mut acc = [0u32; 3];
            for &(i, w) in tap {
                if let Some([b, g, rd, _]) = src.get(i) {
                    acc[0] += u32::from(*rd) * w;
                    acc[1] += u32::from(*g) * w;
                    acc[2] += u32::from(*b) * w;
                }
            }
            write_px(px, acc);
        }
    }
    // Vertical pass.
    let (narrow_px, _) = narrow.as_chunks::<3>();
    let mut out = vec![0u8; out_w * to_usize(shot.height) * 3];
    for (out_row, tap) in out.chunks_exact_mut(out_w * 3).zip(&down) {
        for (x, px) in out_row.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let mut acc = [0u32; 3];
            for &(i, w) in tap {
                if let Some([r0, g0, b0]) = narrow_px.get(i * out_w + x) {
                    acc[0] += u32::from(*r0) * w;
                    acc[1] += u32::from(*g0) * w;
                    acc[2] += u32::from(*b0) * w;
                }
            }
            write_px(px, acc);
        }
    }
    out
}

fn write_px(px: &mut [u8; 3], acc: [u32; 3]) {
    for (dst, v) in px.iter_mut().zip(acc) {
        *dst = u8::try_from((v + ONE / 2) / ONE).unwrap_or(u8::MAX);
    }
}

/// The region at scale 1: the screen's pixels, reordered to RGB.
fn crop(frame: &Frame, shot: &Shot) -> Vec<u8> {
    let r = shot.region;
    let stride = to_usize(frame.width()) * BYTES;
    let row_bytes = to_usize(r.w) * BYTES;
    let mut out = Vec::with_capacity(to_usize(r.w) * to_usize(r.h) * 3);
    for row in 0..to_usize(r.h) {
        let start = (to_usize(r.y) + row) * stride + to_usize(r.x) * BYTES;
        let src = frame
            .pixels()
            .get(start..start + row_bytes)
            .unwrap_or_default();
        for [b, g, rd, _] in src.as_chunks::<BYTES>().0 {
            out.extend_from_slice(&[*rd, *g, *b]);
        }
    }
    out
}

/// For each of `out_n` output pixels, the source pixels it covers and their weights.
fn taps(in_n: u32, out_n: u32) -> Vec<Vec<(usize, u32)>> {
    let ratio = f64::from(in_n) / f64::from(out_n.max(1));
    (0..out_n)
        .map(|o| {
            let start = f64::from(o) * ratio;
            let end = (f64::from(o) + 1.0) * ratio;
            let first = to_usize(crate::geometry::to_u32(start.floor()));
            let last = to_usize(crate::geometry::to_u32(end.ceil())).min(to_usize(in_n));
            let mut tap: Vec<(usize, u32)> = (first..last.max(first + 1))
                .map(|i| {
                    let lo = start.max(i as f64);
                    let hi = end.min(i as f64 + 1.0);
                    let share = ((hi - lo).max(0.0) / ratio * f64::from(ONE)).round();
                    (i, crate::geometry::to_u32(share))
                })
                .collect();
            balance(&mut tap);
            tap
        })
        .collect()
}

/// Makes a tap's weights add up to `ONE` exactly, the rounding put on its largest weight.
fn balance(tap: &mut [(usize, u32)]) {
    let sum: u32 = tap.iter().map(|&(_, w)| w).sum();
    if let Some(big) = tap.iter_mut().max_by_key(|(_, w)| *w) {
        big.1 = (big.1 + ONE).saturating_sub(sum);
    }
}

#[cfg(test)]
#[path = "render_tests.rs"]
mod tests;
