//! Which screen updates count as change when waiting for a still screen (docs/CONTRACT.md T16).
//!
//! A blinking caret repaints the same tile forever, so a screen with a text field in focus would
//! never be still. On macOS the caret fades, cycling through a handful of pictures (seen on a
//! macOS 15 guest: one 64x64 tile, several frames a blink). An update whose every rectangle shows
//! a picture that rectangle showed in its last `REMEMBERED` updates is a flicker, not change. A
//! rectangle with a picture not seen there lately, a new rectangle, or a resize is change.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};

/// The rectangles kept before the memory is dropped and starts again: a screen that changes
/// everywhere is change anyway, so forgetting costs at most one missed flicker.
const MAX_RECTS: usize = 4096;

/// The pictures remembered per rectangle: more than a caret's fade cycle.
const REMEMBERED: usize = 16;

/// A rectangle of the screen: x, y, width, height.
pub type Rect = (u32, u32, u32, u32);

/// The last pictures seen in each rectangle, newest first.
#[derive(Debug, Default)]
pub struct Flicker {
    seen: BTreeMap<Rect, Vec<u64>>,
}

impl Flicker {
    /// No pictures seen yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            seen: BTreeMap::new(),
        }
    }

    /// Forgets everything, as after a resize.
    pub fn clear(&mut self) {
        self.seen.clear();
    }

    /// Notes a rectangle's new pixels and says whether they are a picture the rectangle did not
    /// show in its last `REMEMBERED` updates.
    pub fn is_new(&mut self, rect: Rect, pixels: &[u8]) -> bool {
        let mut h = DefaultHasher::new();
        pixels.hash(&mut h);
        let digest = h.finish();
        if self.seen.len() >= MAX_RECTS && !self.seen.contains_key(&rect) {
            self.seen.clear();
        }
        let recent = self.seen.entry(rect).or_default();
        let known = recent.contains(&digest);
        if !known {
            recent.insert(0, digest);
            recent.truncate(REMEMBERED);
        }
        !known
    }
}

#[cfg(test)]
#[path = "flicker_tests.rs"]
mod tests;
