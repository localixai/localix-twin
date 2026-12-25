//! What a screen twin serves itself sends its clients (docs/CONTRACT.md T60, T67): its size and
//! name, the pictures' changed rectangles in the pixel format each client asked for, and a new size.

use crate::pixels::{BYTES, PixelFormat, WANTED};
use crate::rfb_wire::{ENC_DESKTOP_SIZE, ENC_RAW};

/// The server's init: the screen's size, `WANTED` as its format, its name.
#[must_use]
pub fn server_init(width: u16, height: u16, name: &str) -> Vec<u8> {
    let mut m = Vec::with_capacity(24 + name.len());
    m.extend_from_slice(&width.to_be_bytes());
    m.extend_from_slice(&height.to_be_bytes());
    m.extend_from_slice(&WANTED.to_bytes());
    m.extend_from_slice(&u32::try_from(name.len()).unwrap_or(0).to_be_bytes());
    m.extend_from_slice(name.as_bytes());
    m
}

/// A rectangle of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    /// Left.
    pub x: u16,
    /// Top.
    pub y: u16,
    /// Width.
    pub w: u16,
    /// Height.
    pub h: u16,
}

fn rect_head(m: &mut Vec<u8>, r: Rect, encoding: i32) {
    for v in [r.x, r.y, r.w, r.h] {
        m.extend_from_slice(&v.to_be_bytes());
    }
    m.extend_from_slice(&encoding.to_be_bytes());
}

/// A framebuffer update of `rects` taken from `pixels`, a `width`-wide screen in `WANTED`'s
/// format, in the client's own; rectangles reaching outside it are cut to it.
#[must_use]
pub fn update(pixels: &[u8], width: u16, rects: &[Rect], format: &PixelFormat) -> Vec<u8> {
    let stride = usize::from(width) * BYTES;
    let bytes: usize = rects
        .iter()
        .map(|r| 12 + usize::from(r.w) * usize::from(r.h) * format.bytes())
        .sum();
    let mut m = Vec::with_capacity(4 + bytes);
    m.extend_from_slice(&[0, 0]);
    m.extend_from_slice(&u16::try_from(rects.len()).unwrap_or(u16::MAX).to_be_bytes());
    for r in rects {
        rect_head(&mut m, *r, ENC_RAW);
        let row = usize::from(r.w) * BYTES;
        for y in usize::from(r.y)..usize::from(r.y) + usize::from(r.h) {
            let at = y * stride + usize::from(r.x) * BYTES;
            match pixels.get(at..at + row) {
                Some(px) if *format == WANTED => m.extend_from_slice(px),
                Some(px) => format.write(px, &mut m),
                None => m.resize(m.len() + usize::from(r.w) * format.bytes(), 0),
            }
        }
    }
    m
}

/// An update saying the screen is now `width` by `height`.
#[must_use]
pub fn resize(width: u16, height: u16) -> Vec<u8> {
    let mut m = vec![0, 0, 0, 1];
    rect_head(
        &mut m,
        Rect {
            x: 0,
            y: 0,
            w: width,
            h: height,
        },
        ENC_DESKTOP_SIZE,
    );
    m
}

#[cfg(test)]
#[path = "rfb_update_tests.rs"]
mod tests;
