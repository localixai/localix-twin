//! Whether a screen shows its desktop. On macOS (docs/CONTRACT.md T43) it is the Dock drawn with
//! its icons. On the way there a guest shows black with the Apple logo, then a plain grey desktop
//! with only the menu bar, both still for many seconds, so a still screen says nothing; the
//! Dock's coloured icons in the band at the bottom of the screen appear only once it is drawn.
//! On a Linux image (T57) it is the panel across the top: the boot's text and the empty screen
//! after it are both black there.

use crate::frame::Frame;

/// The share of the band, in thousandths, that must be strongly coloured.
const ENOUGH: u64 = 50;

/// A pixel an icon could hold: one channel well above another, and not dark.
fn coloured([r, g, b]: [u8; 3]) -> bool {
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    hi > 90 && hi - lo > 60
}

/// True when the band where the Dock sits (93 % to 99 % of the height) is at least 5 %
/// strongly coloured. Measured on a 3024x1964 guest: 0 % on the boot screen and on the grey
/// desktop, 27 % once the Dock is drawn.
#[must_use]
pub fn drawn(frame: &Frame) -> bool {
    let (w, h) = (frame.width(), frame.height());
    let (top, bottom) = (h / 100 * 93, h / 100 * 99);
    let (mut seen, mut hit) = (0u64, 0u64);
    for y in (top..bottom).step_by(2) {
        for x in (0..w).step_by(2) {
            seen += 1;
            hit += u64::from(coloured(frame.rgb(x, y)));
        }
    }
    seen > 0 && hit * 1000 >= seen * ENOUGH
}

/// The share of the top strip, in thousandths, that must not be black.
const PANEL: u64 = 700;

/// True when the strip where the Linux image's panel sits (the top 2 % of the height) is mostly
/// not black. Measured on a 1280x800 guest: the boot's text and the empty screen are (1, 1, 1)
/// and (0, 0, 0) there, the dark panel is (53, 53, 53) from edge to edge.
#[must_use]
pub fn panel_drawn(frame: &Frame) -> bool {
    let (w, h) = (frame.width(), frame.height());
    let (mut seen, mut hit) = (0u64, 0u64);
    for y in 0..(h / 50).max(1).min(h) {
        for x in (0..w).step_by(4) {
            let [r, g, b] = frame.rgb(x, y);
            seen += 1;
            hit += u64::from(r.max(g).max(b) > 30);
        }
    }
    seen > 0 && hit * 1000 >= seen * PANEL
}

#[cfg(test)]
#[path = "desktop_tests.rs"]
mod tests;
