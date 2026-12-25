//! Tests of the wheel's finger: it goes against the wheel, never leaves the screen, and every one
//! that went down lifts.

use super::{Dot, Wheel};
use crate::view_wire::{Phase, Scroll};

fn turn(w: &mut Wheel, y: f64, dy: f64) -> Vec<Dot> {
    w.turn(Scroll {
        x: 0.5,
        y,
        dx: 0.0,
        dy,
    })
}

#[test]
fn showing_what_is_below_moves_the_finger_up() {
    let mut w = Wheel::default();
    let first = turn(&mut w, 0.5, 0.1);
    assert_eq!(first.len(), 2);
    assert_eq!((first[0].phase, first[1].phase), (Phase::Down, Phase::Move));
    assert!((first[0].y - 0.5).abs() < 1e-9 && (first[1].y - 0.4).abs() < 1e-9);
    let next = turn(&mut w, 0.5, 0.1);
    assert_eq!(next.len(), 1, "the same finger goes on");
    assert!((next[0].y - 0.3).abs() < 1e-9);
    let up = w.rest().unwrap();
    assert_eq!(up.phase, Phase::Up);
    assert!((up.y - 0.3).abs() < 1e-9);
    assert_eq!(w.rest(), None);
}

#[test]
fn a_long_scroll_lifts_and_goes_on_from_where_it_began() {
    let mut w = Wheel::default();
    let mut touching = false;
    for _ in 0..40 {
        for d in turn(&mut w, 0.5, 0.2) {
            assert!((0.03..=0.97).contains(&d.y), "{d:?}");
            assert_eq!(touching, d.phase != Phase::Down, "{d:?}");
            touching = d.phase != Phase::Up;
        }
    }
    assert!(w.rest().is_some());
}

#[test]
fn it_never_begins_where_the_phone_reads_its_own_gestures() {
    let mut w = Wheel::default();
    let d = turn(&mut w, 1.0, 0.1);
    assert!(d[0].y <= 0.92, "{d:?}");
}

#[test]
fn a_wheel_that_does_not_turn_touches_nothing() {
    let mut w = Wheel::default();
    assert!(turn(&mut w, 0.5, 0.0).is_empty());
    assert!(turn(&mut w, 0.5, f64::NAN).is_empty());
    assert!(!w.touches());
}
