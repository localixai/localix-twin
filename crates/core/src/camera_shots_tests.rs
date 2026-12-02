//! Shots: presses that fit one crop together share its middle; far, late or split by typing, not.

use super::centers;
use crate::camera::{Act, Area};

fn press(t: f64, x: f64, y: f64) -> Act {
    Act::Press { t, x, y }
}

#[test]
fn keys_of_a_calculator_are_one_shot() {
    let acts = [
        press(0.0, 680.0, 1530.0),
        press(800.0, 790.0, 1530.0),
        press(1600.0, 790.0, 1310.0),
        press(2600.0, 1000.0, 1310.0),
        press(3600.0, 1000.0, 1640.0),
    ];
    let c = centers(&acts, (500.0, 890.0), |_| None);
    let mid = Some((840.0, 1475.0));
    assert!(c.iter().all(|&x| x == mid), "{c:?}");
}

#[test]
fn a_press_too_far_or_too_late_starts_a_new_shot() {
    let acts = [
        press(0.0, 100.0, 100.0),
        press(500.0, 200.0, 100.0),
        press(1000.0, 1500.0, 100.0),
        press(6000.0, 1520.0, 100.0),
    ];
    let c = centers(&acts, (500.0, 500.0), |_| None);
    assert_eq!(c[0], Some((150.0, 100.0)));
    assert_eq!(c[1], Some((150.0, 100.0)));
    assert_eq!(c[2], Some((1500.0, 100.0)));
    assert_eq!(c[3], Some((1520.0, 100.0)));
}

#[test]
fn typing_into_a_found_line_ends_a_shot_and_typing_elsewhere_joins_it() {
    let line = Area {
        x0: 0.0,
        y0: 0.0,
        x1: 10.0,
        y1: 10.0,
    };
    let acts = [
        press(0.0, 100.0, 100.0),
        Act::Type {
            t: 300.0,
            until: 900.0,
            area: None,
        },
        Act::Type {
            t: 1200.0,
            until: 1800.0,
            area: Some(line),
        },
        press(2000.0, 140.0, 100.0),
        Act::Point {
            t: 2100.0,
            x: 0.0,
            y: 0.0,
        },
    ];
    let c = centers(&acts, (500.0, 500.0), |_| Some((120.0, 100.0)));
    assert_eq!(c[0], Some((110.0, 100.0)));
    assert_eq!(c[1], Some((110.0, 100.0)));
    assert_eq!(c[2], None);
    assert_eq!(c[3], Some((140.0, 100.0)));
    assert_eq!(c[4], None);
}
