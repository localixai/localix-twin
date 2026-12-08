//! Tests of the frame comparison.

use super::{TILE, changed, dark_edges, from_bgra, to_wanted};
use crate::rfb_server::Rect;

#[test]
fn rgb_becomes_blue_green_red_zero() {
    assert_eq!(to_wanted(&[1, 2, 3, 4, 5, 6]), [3, 2, 1, 0, 6, 5, 4, 0]);
}

#[test]
fn a_still_screen_has_no_change() {
    let f = vec![7u8; 200 * 130 * 4];
    assert!(changed(&f, &f, 200, 130).is_empty());
}

#[test]
fn changed_tiles_in_a_row_join_and_edges_are_cut() {
    let (w, h) = (200, 130);
    let old = vec![0u8; w * h * 4];
    let mut new = old.clone();
    for x in [10, 70, 199] {
        new[(5 * w + x) * 4] = 1;
    }
    new[(129 * w + 3) * 4] = 1;
    assert_eq!(
        changed(&old, &new, w, h),
        [
            Rect {
                x: 0,
                y: 0,
                w: u16::try_from(2 * TILE).unwrap(),
                h: 64
            },
            Rect {
                x: 192,
                y: 0,
                w: 8,
                h: 64
            },
            Rect {
                x: 0,
                y: 128,
                w: 64,
                h: 2
            },
        ]
    );
}

#[test]
fn another_size_is_the_whole_screen() {
    assert_eq!(
        changed(&[0; 16], &[0; 32], 4, 2),
        [Rect {
            x: 0,
            y: 0,
            w: 4,
            h: 2
        }]
    );
}

#[test]
fn bgra_rows_lose_their_padding_and_alpha() {
    let rows = [
        1, 2, 3, 255, 4, 5, 6, 255, 9, 9, 7, 8, 9, 255, 10, 11, 12, 255, 9, 9,
    ];
    assert_eq!(
        from_bgra(&rows, 2, 2, 10),
        [1, 2, 3, 0, 4, 5, 6, 0, 7, 8, 9, 0, 10, 11, 12, 0]
    );
    assert_eq!(from_bgra(&rows[..12], 2, 2, 10), [1, 2, 3, 0, 4, 5, 6, 0]);
}

#[test]
fn a_boot_logo_has_dark_edges_and_a_home_screen_does_not() {
    let (w, h) = (4, 20);
    let mut logo = vec![0u8; w * h * 4];
    let middle = (h / 2) * w * 4;
    logo[middle..middle + 4].copy_from_slice(&[255, 255, 255, 0]);
    assert!(dark_edges(&logo, w, h));
    let mut home = logo.clone();
    home[4..8].copy_from_slice(&[200, 200, 200, 0]);
    assert!(!dark_edges(&home, w, h));
    let mut dock = logo.clone();
    let last = (h - 1) * w * 4;
    dock[last..last + 4].copy_from_slice(&[0, 90, 0, 0]);
    assert!(!dark_edges(&dock, w, h));
}
