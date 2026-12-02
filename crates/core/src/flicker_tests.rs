//! A blinking caret is not change; a new picture is.

use super::Flicker;

const TILE: (u32, u32, u32, u32) = (192, 128, 64, 64);

#[test]
fn a_caret_blinking_settles_after_its_two_pictures() {
    let mut f = Flicker::default();
    assert!(f.is_new(TILE, b"on"));
    assert!(f.is_new(TILE, b"off"));
    for _ in 0..10 {
        assert!(!f.is_new(TILE, b"on"));
        assert!(!f.is_new(TILE, b"off"));
    }
}

#[test]
fn a_fading_caret_settles_after_one_cycle() {
    let mut f = Flicker::default();
    let cycle: Vec<Vec<u8>> = (0u8..8).chain((0u8..8).rev()).map(|i| vec![i]).collect();
    let first: usize = cycle.iter().filter(|p| f.is_new(TILE, p)).count();
    assert_eq!(first, 8);
    for _ in 0..5 {
        assert!(cycle.iter().all(|p| !f.is_new(TILE, p)));
    }
}

#[test]
fn a_third_picture_is_change() {
    let mut f = Flicker::default();
    f.is_new(TILE, b"on");
    f.is_new(TILE, b"off");
    assert!(f.is_new(TILE, b"typed a letter"));
    assert!(f.is_new(TILE, b"typed two"));
}

#[test]
fn the_same_picture_elsewhere_is_change() {
    let mut f = Flicker::default();
    f.is_new(TILE, b"a");
    assert!(f.is_new((0, 0, 64, 64), b"a"));
}

#[test]
fn a_cleared_memory_counts_again() {
    let mut f = Flicker::default();
    f.is_new(TILE, b"a");
    f.clear();
    assert!(f.is_new(TILE, b"a"));
}
