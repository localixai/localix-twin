//! Clicks, wheels and drags.

use super::{Button, click, drag, scroll};

#[test]
fn a_double_right_click_presses_twice() {
    let ev = click(5, 6, Button::Right, true);
    assert_eq!(ev.iter().filter(|e| e.mask == 4).count(), 2);
    assert_eq!(ev.last().unwrap().mask, 0);
}

#[test]
fn wheel_notches() {
    assert_eq!(
        scroll(1, 1, -2, 0).iter().filter(|e| e.mask == 8).count(),
        2
    );
    assert_eq!(
        scroll(1, 1, 0, 3).iter().filter(|e| e.mask == 64).count(),
        3
    );
}

#[test]
fn a_drag_ends_released_at_the_second_point() {
    let ev = drag((10, 10), (100, 50));
    assert_eq!(ev[1].mask, 1);
    let last_held = ev.iter().rev().find(|e| e.mask == 1).unwrap();
    assert_eq!((last_held.x, last_held.y), (100, 50));
    assert_eq!(ev.last().unwrap().mask, 0);
}
