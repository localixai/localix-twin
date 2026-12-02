//! The framebuffer a screen session holds (docs/CONTRACT.md T34): pixels in the wanted format
//! (blue, green, red, padding), kept current by Raw rectangles, resized when the desktop is, and
//! knowing when a full frame has arrived.

use crate::code::{Code, Failure};
use crate::pixels::BYTES;

/// A screen's pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    covered: u64,
}

impl Frame {
    /// A black frame of the size.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; area(width, height).saturating_mul(BYTES)],
            covered: 0,
        }
    }

    /// The width.
    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// The height.
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// The pixels, row by row, four bytes each (blue, green, red, padding).
    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// A new size: the pixels start black and the frame is not complete again until covered.
    pub fn resize(&mut self, width: u32, height: u32) {
        *self = Self::new(width, height);
    }

    /// Forgets what was covered, so `complete` waits for a whole new frame.
    pub fn reset_coverage(&mut self) {
        self.covered = 0;
    }

    /// Whether Raw rectangles since the last reset cover the frame's area.
    #[must_use]
    pub fn complete(&self) -> bool {
        self.covered >= u64::from(self.width) * u64::from(self.height)
    }

    /// Writes one Raw rectangle of pixels in the wanted format.
    ///
    /// # Errors
    /// `engine` when the rectangle leaves the frame or its data is short.
    pub fn apply_raw(
        &mut self,
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        data: &[u8],
    ) -> Result<(), Failure> {
        let fits = x.checked_add(w).is_some_and(|r| r <= self.width)
            && y.checked_add(h).is_some_and(|b| b <= self.height);
        let row = to_usize(w).saturating_mul(BYTES);
        if !fits || data.len() < row.saturating_mul(to_usize(h)) {
            return Err(Failure::new(
                Code::Engine,
                format!(
                    "a rectangle {x},{y} {w}x{h} does not fit the {}x{} screen",
                    self.width, self.height
                ),
            ));
        }
        let stride = to_usize(self.width).saturating_mul(BYTES);
        let left = to_usize(x).saturating_mul(BYTES);
        if row > 0 {
            for (i, src) in data.chunks_exact(row).take(to_usize(h)).enumerate() {
                let start = (to_usize(y) + i) * stride + left;
                if let Some(dst) = self.pixels.get_mut(start..start + row) {
                    dst.copy_from_slice(src);
                }
            }
        }
        self.covered = self.covered.saturating_add(u64::from(w) * u64::from(h));
        Ok(())
    }

    /// The red, green and blue of a pixel, black outside the frame.
    #[must_use]
    pub fn rgb(&self, x: u32, y: u32) -> [u8; 3] {
        let at = (to_usize(y) * to_usize(self.width) + to_usize(x)) * BYTES;
        match self.pixels.get(at..at + 3) {
            Some([b, g, r]) => [*r, *g, *b],
            _ => [0, 0, 0],
        }
    }
}

/// `width * height` as a count of pixels.
fn area(width: u32, height: u32) -> usize {
    to_usize(width).saturating_mul(to_usize(height))
}

/// A `u32` as a `usize` (every target this builds for has at least 32-bit pointers).
#[must_use]
pub fn to_usize(n: u32) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}

#[cfg(test)]
#[path = "frame_tests.rs"]
mod tests;
