//! The edit: dead stretches cut to a breath, the start and the end kept a moment, a moving screen
//! or an act never cut, times mapped onto the film.

use super::{Edit, plan, still};
use crate::camera::Act;
use crate::typed_area::Luma;

fn press(t: f64) -> Act {
    Act::Press { t, x: 0.0, y: 0.0 }
}

/// Still everywhere but where `moving` says, sampled every 100 ms over `ms`.
fn samples(ms: usize, moving: &[(usize, usize)]) -> Vec<bool> {
    (0..ms / 100)
        .map(|i| {
            !moving
                .iter()
                .any(|&(a, b)| i * 100 < b && (i + 1) * 100 > a)
        })
        .collect()
}

#[test]
fn with_no_samples_or_kept_pauses_the_range_is_all() {
    let e = plan(&[press(5000.0)], 10_000.0, None, None);
    assert_eq!(e.keep(), &[(0.0, 10_000.0)]);
    let e = plan(&[], 10_000.0, Some((2000.0, 4000.0)), None);
    assert_eq!(e.keep(), &[(2000.0, 4000.0)]);
    assert_eq!(e.ms(), 2000.0);
}

#[test]
fn a_dead_middle_is_cut_to_a_breath_and_the_ends_are_kept_a_moment() {
    // Acts at 3 s and 20 s; nothing moves between them, nor before or after.
    let acts = [press(3000.0), press(20_000.0)];
    let s = samples(30_000, &[]);
    let e = plan(&acts, 30_000.0, None, Some((&s, 100.0)));
    // Dead: 0..2.5 s (start), 3.7..19.5 s (middle), 20.7..30 s (end).
    assert_eq!(
        e.keep(),
        &[(1800.0, 3925.0), (19_275.0, 21_900.0)],
        "{:?}",
        e.keep()
    );
    assert_eq!(e.map(3000.0), 1200.0);
    assert_eq!(e.map(20_000.0), 2125.0 + 725.0);
    assert_eq!(
        e.map(10_000.0),
        2125.0,
        "a time cut out falls where the cut is"
    );
}

#[test]
fn a_moving_screen_and_a_short_pause_are_never_cut() {
    // An app opening from 4 s to 9 s with nothing done; a 1 s pause between two presses.
    let acts = [press(3000.0), press(10_000.0), press(11_000.0)];
    let s = samples(12_000, &[(4000, 9000)]);
    let e = plan(&acts, 12_000.0, None, Some((&s, 100.0)));
    assert_eq!(e.keep(), &[(1800.0, 12_000.0)], "{:?}", e.keep());
}

#[test]
fn acts_move_onto_the_films_time() {
    let e = Edit {
        keep: vec![(1000.0, 2000.0), (5000.0, 6000.0)],
    };
    let acts = e.acts(&[
        Act::Type {
            t: 1500.0,
            until: 5500.0,
            area: None,
        },
        Act::Point {
            t: 500.0,
            x: 1.0,
            y: 2.0,
        },
    ]);
    assert_eq!(
        acts[0],
        Act::Type {
            t: 500.0,
            until: 1500.0,
            area: None
        }
    );
    assert_eq!(
        acts[1],
        Act::Point {
            t: 0.0,
            x: 1.0,
            y: 2.0
        }
    );
}

#[test]
fn a_blinking_caret_is_still_and_a_window_is_not() {
    let w = 200;
    let a = Luma {
        width: w,
        height: 100,
        px: vec![30; w * 100],
    };
    let mut caret = a.clone();
    for y in 50..55 {
        if let Some(p) = caret.px.get_mut(y * w + 60) {
            *p = 220;
        }
    }
    assert!(still(&a, &caret));
    let mut window = a.clone();
    for p in window.px.iter_mut().skip(40 * w).take(20 * w) {
        *p = 200;
    }
    assert!(!still(&a, &window));
    let mut clock = a.clone();
    for p in clock.px.iter_mut().take(3 * w) {
        *p = 250;
    }
    assert!(still(&a, &clock), "the menu bar is left out");
}
