//! A guest display's modes and which one a size means (docs/CONTRACT.md T42, T44). A size is in
//! points; macOS lists a low-resolution twin beside every HiDPI mode of the same points, so the
//! first mode of those points can be the blurry one. The HiDPI one wins.

use crate::code::Failure;
use serde_json::{Value, json};

/// One display mode: its size in points and in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mode {
    /// Width in points.
    pub width: u32,
    /// Height in points.
    pub height: u32,
    /// Width in pixels.
    pub pixel_width: u32,
    /// Height in pixels.
    pub pixel_height: u32,
}

impl Mode {
    /// Pixels per point: 2 on a Retina mode.
    #[must_use]
    pub fn scale(&self) -> f64 {
        f64::from(self.pixel_width) / f64::from(self.width.max(1))
    }

    /// The mode as answers give it.
    #[must_use]
    pub fn to_json(&self) -> Value {
        json!({ "width": self.width, "height": self.height, "pixelWidth": self.pixel_width,
            "pixelHeight": self.pixel_height, "scale": self.scale() })
    }

    /// One line for a person.
    #[must_use]
    pub fn text(&self) -> String {
        format!(
            "{}x{} points, {}x{} pixels, scale {}",
            self.width,
            self.height,
            self.pixel_width,
            self.pixel_height,
            self.scale()
        )
    }
}

/// Reads `<width>x<height>`.
///
/// # Errors
/// `usage` for anything else or a zero.
pub fn parse_size(text: &str) -> Result<(u32, u32), Failure> {
    let bad = || {
        Failure::usage(format!(
            "size {text:?}: expected <width>x<height> in points"
        ))
    };
    let (w, h) = text.split_once('x').ok_or_else(bad)?;
    let n = |t: &str| t.parse::<u32>().ok().filter(|&v| v > 0).ok_or_else(bad);
    Ok((n(w)?, n(h)?))
}

/// The mode `width` x `height` (points) means among `modes` (T42).
///
/// # Errors
/// `usage` naming the sizes there are, when none fits.
pub fn pick(modes: &[Mode], width: u32, height: u32) -> Result<Mode, Failure> {
    let points = || {
        modes
            .iter()
            .filter(move |m| m.width == width && m.height == height)
    };
    let hidpi = points().find(|m| {
        u64::from(m.pixel_width) == 2 * u64::from(width)
            && u64::from(m.pixel_height) == 2 * u64::from(height)
    });
    let most = || points().max_by_key(|m| m.pixel_width);
    let pixels = || {
        modes
            .iter()
            .find(|m| m.pixel_width == width && m.pixel_height == height)
    };
    hidpi.or_else(most).or_else(pixels).copied().ok_or_else(|| {
        let mut sizes: Vec<String> = modes
            .iter()
            .map(|m| format!("{}x{}", m.width, m.height))
            .collect();
        sizes.sort();
        sizes.dedup();
        Failure::usage(format!(
            "no mode {width}x{height}; this display offers {}",
            sizes.join(", ")
        ))
    })
}

#[cfg(test)]
#[path = "display_tests.rs"]
mod tests;
