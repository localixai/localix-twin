//! Tests of an iOS twin's input.

use super::{Action, Finger, HOME, LOCK, Phase, key};

const SCREEN: (u16, u16) = (101, 201);

fn touch(a: &[Action]) -> Vec<(f64, f64, Phase)> {
    a.iter()
        .filter_map(|a| match *a {
            Action::Touch { x, y, phase } => Some((x, y, phase)),
            Action::Key { .. } | Action::Button { .. } => None,
        })
        .collect()
}

#[test]
fn a_press_drag_and_release_is_one_finger() {
    let mut f = Finger::default();
    assert!(f.event(0, 10, 10, SCREEN).is_empty());
    assert_eq!(
        touch(&f.event(1, 50, 100, SCREEN)),
        [(0.5, 0.5, Phase::Down)]
    );
    assert_eq!(
        touch(&f.event(1, 100, 200, SCREEN)),
        [(1.0, 1.0, Phase::Move)]
    );
    assert_eq!(touch(&f.event(0, 0, 0, SCREEN)), [(0.0, 0.0, Phase::Up)]);
    assert!(f.event(0, 5, 5, SCREEN).is_empty());
}

#[test]
fn the_wheel_alone_is_nothing() {
    let mut f = Finger::default();
    assert!(f.event(8, 10, 10, SCREEN).is_empty());
    assert!(f.event(16, 10, 10, SCREEN).is_empty());
}

#[test]
fn a_position_past_the_edge_stays_on_the_screen() {
    let mut f = Finger::default();
    let t = touch(&f.event(1, 900, 900, SCREEN));
    assert_eq!(t, [(1.0, 1.0, Phase::Down)]);
}

#[test]
fn letters_and_digits_are_their_usages() {
    assert_eq!(
        key(true, u32::from(b'a')),
        [Action::Key {
            usage: 0x04,
            down: true
        }]
    );
    assert_eq!(
        key(false, u32::from(b'z')),
        [Action::Key {
            usage: 0x1d,
            down: false
        }]
    );
    assert_eq!(
        key(true, u32::from(b'1')),
        [Action::Key {
            usage: 0x1e,
            down: true
        }]
    );
    assert_eq!(
        key(true, u32::from(b'0')),
        [Action::Key {
            usage: 0x27,
            down: true
        }]
    );
}

#[test]
fn a_shifted_character_holds_shift_around_its_key() {
    assert_eq!(
        key(true, u32::from(b'A')),
        [
            Action::Key {
                usage: 0xe1,
                down: true
            },
            Action::Key {
                usage: 0x04,
                down: true
            }
        ]
    );
    assert_eq!(
        key(false, u32::from(b'A')),
        [
            Action::Key {
                usage: 0x04,
                down: false
            },
            Action::Key {
                usage: 0xe1,
                down: false
            }
        ]
    );
    let usage = |c: u8| match key(true, u32::from(c)).as_slice() {
        [Action::Key { usage: 0xe1, .. }, Action::Key { usage, .. }] => *usage,
        other => panic!("{c}: {other:?}"),
    };
    assert_eq!(usage(b'!'), 0x1e);
    assert_eq!(usage(b'('), 0x26);
    assert_eq!(usage(b')'), 0x27);
    assert_eq!(usage(b'?'), 0x38);
}

#[test]
fn named_keys_and_buttons() {
    assert_eq!(
        key(true, 0xff0d),
        [Action::Key {
            usage: 0x28,
            down: true
        }]
    );
    assert_eq!(
        key(true, 0xff08),
        [Action::Key {
            usage: 0x2a,
            down: true
        }]
    );
    assert_eq!(
        key(true, 0xffc9),
        [Action::Key {
            usage: 0x45,
            down: true
        }]
    );
    assert_eq!(
        key(true, 0xffeb),
        [Action::Key {
            usage: 0xe3,
            down: true
        }]
    );
    assert_eq!(
        key(true, 0x1008_ff18),
        [Action::Button {
            code: HOME,
            down: true
        }]
    );
    assert_eq!(
        key(false, 0x1008_ff2a),
        [Action::Button {
            code: LOCK,
            down: false
        }]
    );
}

#[test]
fn a_key_the_device_has_not_is_nothing() {
    assert!(key(true, 0x1008_ff26).is_empty());
    assert!(key(true, 0x0100_0436).is_empty());
    assert!(key(true, 0xe9).is_empty());
}

/// `Keymap::can_type` lets these through, so none of them may be dropped here.
#[test]
fn every_printable_ascii_character_has_a_key() {
    for c in ' '..='~' {
        assert!(!key(true, u32::from(c)).is_empty(), "{c:?}");
    }
}
