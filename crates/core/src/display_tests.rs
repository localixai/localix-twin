//! Which mode a size means: the HiDPI one over its low-resolution twin.

use super::{Mode, parse_size, pick};
use crate::code::Code;

const fn mode(width: u32, height: u32, pixel_width: u32, pixel_height: u32) -> Mode {
    Mode {
        width,
        height,
        pixel_width,
        pixel_height,
    }
}

/// What a 3024x1964 Retina guest listed, the 1x twin first.
const GUEST: [Mode; 4] = [
    mode(1512, 982, 1512, 982),
    mode(1512, 982, 3024, 1964),
    mode(3024, 1964, 3024, 1964),
    mode(1024, 665, 2048, 1330),
];

#[test]
fn the_hidpi_mode_wins_over_its_low_resolution_twin() {
    let m = pick(&GUEST, 1512, 982).unwrap();
    assert_eq!(m, mode(1512, 982, 3024, 1964));
    assert!((m.scale() - 2.0).abs() < f64::EPSILON);
}

#[test]
fn without_a_2x_mode_the_one_with_most_pixels_wins_then_pixels() {
    let modes = [mode(800, 600, 800, 600), mode(800, 600, 1200, 900)];
    assert_eq!(pick(&modes, 800, 600).unwrap().pixel_width, 1200);
    assert_eq!(
        pick(&GUEST, 2048, 1330).unwrap(),
        mode(1024, 665, 2048, 1330)
    );
    assert_eq!(
        pick(&GUEST, 3024, 1964).unwrap(),
        mode(3024, 1964, 3024, 1964)
    );
}

#[test]
fn a_size_with_no_mode_is_usage_naming_the_sizes() {
    let f = pick(&GUEST, 7, 5).unwrap_err();
    assert_eq!(f.code, Code::Usage);
    assert!(
        f.message.contains("1024x665, 1512x982, 3024x1964"),
        "{}",
        f.message
    );
}

#[test]
fn a_size_reads_width_and_height() {
    assert_eq!(parse_size("1512x982").unwrap(), (1512, 982));
    for bad in ["", "1512", "0x5", "5x0", "axb", "1x2x3"] {
        assert_eq!(parse_size(bad).unwrap_err().code, Code::Usage, "{bad}");
    }
}
