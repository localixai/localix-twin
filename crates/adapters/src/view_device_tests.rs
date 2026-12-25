//! Tests of a turned device's touches: a place on the upright picture is the same place of the
//! device, whichever way it is held.

use super::on_panel;
use twin_vz::Turn;

/// Where a place of the panel is once its picture is turned upright.
fn upright(turn: Turn, (x, y): (f64, f64)) -> (f64, f64) {
    match turn {
        Turn::None => (x, y),
        // A quarter clockwise takes the left edge to the top.
        Turn::Right => (1.0 - y, x),
        Turn::Half => (1.0 - x, 1.0 - y),
        // A quarter back takes the right edge to the top.
        Turn::Left => (y, 1.0 - x),
    }
}

#[test]
fn a_touch_lands_on_what_is_seen_there() {
    for turn in [Turn::None, Turn::Right, Turn::Half, Turn::Left] {
        for seen in [(0.0, 0.0), (0.25, 0.75), (1.0, 0.5)] {
            assert_eq!(upright(turn, on_panel(turn, seen)), seen, "{turn:?}");
        }
    }
}
