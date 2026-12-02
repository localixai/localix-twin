//! Glides: where they end, how long they take, how they move.

use super::{FRAME_MS, MAX_MS, ease, glide};

#[test]
fn a_glide_ends_exactly_at_its_point_and_time() {
    let g = glide((10, 20), (1500, 900), 400, 0);
    let last = g.last().unwrap();
    assert_eq!((last.event.x, last.event.y, last.at_ms), (1500, 900, 400));
    assert_eq!(g.len(), 24, "400 ms at 60 Hz");
}

#[test]
fn a_zero_glide_is_one_event_at_once() {
    let g = glide((10, 20), (30, 40), 0, 1);
    assert_eq!(g.len(), 1);
    assert_eq!((g[0].at_ms, g[0].event.x, g[0].event.mask), (0, 30, 1));
}

#[test]
fn steps_are_a_frame_apart_and_in_order() {
    let g = glide((0, 0), (100, 0), 1000, 0);
    for w in g.windows(2) {
        let gap = f64::from(w[1].at_ms - w[0].at_ms);
        assert!((gap - FRAME_MS).abs() <= 1.0, "gap {gap}");
    }
}

#[test]
fn it_eases_slow_at_both_ends_and_fast_in_the_middle() {
    let g = glide((0, 0), (1000, 0), 1000, 0);
    let dx: Vec<i32> = g
        .windows(2)
        .map(|w| i32::from(w[1].event.x) - i32::from(w[0].event.x))
        .collect();
    let mid = dx[dx.len() / 2];
    assert!(dx[0] < mid && dx[dx.len() - 1] < mid, "{dx:?}");
    assert!(dx.iter().all(|d| *d >= 0), "never goes back: {dx:?}");
}

#[test]
fn the_ease_is_fixed_at_its_ends_and_middle() {
    assert!(ease(0.0).abs() < 1e-12);
    assert!((ease(1.0) - 1.0).abs() < 1e-12);
    assert!((ease(0.5) - 0.5).abs() < 1e-12);
}

#[test]
fn a_held_button_stays_held_and_a_long_glide_is_capped() {
    assert!(
        glide((0, 0), (9, 9), 200, 1)
            .iter()
            .all(|t| t.event.mask == 1)
    );
    assert_eq!(
        glide((0, 0), (9, 9), u32::MAX, 0).last().unwrap().at_ms,
        MAX_MS
    );
}
