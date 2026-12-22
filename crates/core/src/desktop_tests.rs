//! The desktop is drawn only with the Dock's icons in its band, or a Linux panel at the top.

use super::{drawn, panel_drawn};
use crate::frame::Frame;

/// A frame of one colour, with `band` (from the top, in rows) painted another.
fn frame(ground: [u8; 3], band: Option<(u32, u32, [u8; 3])>) -> Frame {
    let (w, h) = (100u32, 100u32);
    let mut px = Vec::new();
    for y in 0..h {
        for _ in 0..w {
            let [r, g, b] = match band {
                Some((from, to, c)) if (from..to).contains(&y) => c,
                _ => ground,
            };
            px.extend_from_slice(&[b, g, r, 0]);
        }
    }
    let mut f = Frame::new(w, h);
    f.apply_raw(0, 0, w, h, &px).unwrap();
    f
}

#[test]
fn black_and_grey_are_not_drawn_icons_are() {
    assert!(!drawn(&frame([0, 0, 0], None)), "the boot screen");
    assert!(!drawn(&frame([46, 46, 48], None)), "the grey desktop");
    assert!(
        !drawn(&frame([46, 46, 48], Some((0, 3, [255, 255, 255])))),
        "a menu bar alone"
    );
    assert!(
        drawn(&frame([10, 10, 10], Some((93, 99, [30, 120, 240])))),
        "the Dock's icons"
    );
    assert!(
        !drawn(&frame([10, 10, 10], Some((40, 60, [30, 120, 240])))),
        "colour elsewhere"
    );
}

#[test]
fn a_linux_desktop_is_its_panel_not_the_boot() {
    assert!(!panel_drawn(&frame([0, 0, 0], None)), "the empty screen");
    assert!(!panel_drawn(&frame([1, 1, 1], None)), "the console's black");
    assert!(
        !panel_drawn(&frame([1, 1, 1], Some((10, 60, [170, 170, 170])))),
        "the boot's text below the strip"
    );
    assert!(
        panel_drawn(&frame([5, 5, 5], Some((0, 3, [53, 53, 53])))),
        "the dark panel"
    );
    assert!(panel_drawn(&frame([240, 240, 240], None)), "a light theme");
}
