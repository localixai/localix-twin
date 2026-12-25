//! Tests of a viewer's input on an iPhone twin: what each message becomes, and that whatever went
//! down is let go when the viewer leaves.

use super::{Do, Ios};
use crate::sim_input::{Action, Phase as Finger};
use crate::view_wire::{Button, Input, Phase, Pointer, Press, Scroll};

fn at(id: i64, phase: Phase, x: f64, button: i64) -> Input {
    Input::Pointer(Pointer {
        id,
        phase,
        x,
        y: 0.5,
        button,
    })
}

fn press(down: bool, code: &str) -> Input {
    Input::Press(Press {
        down,
        code: code.into(),
        key: String::new(),
    })
}

fn touch(x: f64, phase: Finger) -> Do {
    Do::Act(Action::Touch { x, y: 0.5, phase })
}

#[test]
fn a_mouse_is_one_finger_and_only_its_left_button() {
    let mut i = Ios::default();
    assert_eq!(i.act(at(0, Phase::Hover, 0.1, 0)).unwrap(), []);
    assert_eq!(i.act(at(0, Phase::Move, 0.1, 0)).unwrap(), []);
    assert_eq!(i.act(at(0, Phase::Down, 0.1, 2)).unwrap(), []);
    assert_eq!(
        i.act(at(0, Phase::Down, 0.1, 0)).unwrap(),
        [touch(0.1, Finger::Down)]
    );
    assert_eq!(
        i.act(at(0, Phase::Move, 7.0, 0)).unwrap(),
        [touch(1.0, Finger::Move)],
        "it stays on the screen"
    );
    assert_eq!(
        i.act(at(0, Phase::Up, 0.3, 0)).unwrap(),
        [touch(0.3, Finger::Up)]
    );
    assert_eq!(i.leave(), []);
}

#[test]
fn two_fingers_go_together_and_lift_together() {
    let mut i = Ios::default();
    i.act(at(0, Phase::Down, 0.4, 0)).unwrap();
    let pinch = |a, b, phase| Do::Pinch {
        a: (a, 0.5),
        b: (b, 0.5),
        phase,
    };
    assert_eq!(
        i.act(at(1, Phase::Down, 0.6, 0)).unwrap(),
        [pinch(0.4, 0.6, Finger::Down)]
    );
    assert_eq!(
        i.act(at(1, Phase::Move, 0.8, 0)).unwrap(),
        [pinch(0.4, 0.8, Finger::Move)]
    );
    assert_eq!(
        i.act(at(0, Phase::Up, 0.4, 0)).unwrap(),
        [pinch(0.4, 0.8, Finger::Up)]
    );
    assert_eq!(i.act(at(1, Phase::Up, 0.8, 0)).unwrap(), []);
    assert_eq!(
        i.act(at(2, Phase::Down, 0.8, 0)).unwrap(),
        [],
        "a third is none"
    );
}

#[test]
fn a_viewer_that_leaves_lets_go_of_what_it_holds() {
    let mut i = Ios::default();
    i.act(at(0, Phase::Down, 0.4, 0)).unwrap();
    i.act(press(true, "ShiftLeft")).unwrap();
    assert_eq!(i.act(press(true, "ShiftLeft")).unwrap(), [], "a repeat");
    assert_eq!(
        i.leave(),
        [
            touch(0.4, Finger::Up),
            Do::Act(Action::Key {
                usage: 0xe1,
                down: false
            })
        ]
    );
    assert_eq!(i.leave(), []);
    assert_eq!(i.act(press(false, "ShiftLeft")).unwrap(), []);
}

#[test]
fn the_wheels_finger_lifts_before_another_goes_down() {
    let mut i = Ios::default();
    let s = Input::Scroll(Scroll {
        x: 0.5,
        y: 0.5,
        dx: 0.0,
        dy: 0.1,
    });
    assert_eq!(i.act(s.clone()).unwrap().len(), 2);
    assert!(i.resting());
    let down = i.act(at(0, Phase::Down, 0.2, 0)).unwrap();
    assert!(
        matches!(
            down[..],
            [
                Do::Act(Action::Touch {
                    phase: Finger::Up,
                    ..
                }),
                Do::Act(Action::Touch {
                    phase: Finger::Down,
                    ..
                })
            ]
        ),
        "{down:?}"
    );
    assert_eq!(
        i.act(s).unwrap(),
        [],
        "the wheel does nothing under a finger"
    );
}

#[test]
fn text_is_typed_where_the_keyboard_has_it_and_pasted_where_not() {
    let mut i = Ios::default();
    let typed = i.act(Input::Text("aB".into())).unwrap();
    let keys: Vec<(u32, bool)> = typed
        .iter()
        .filter_map(|d| match d {
            Do::Act(Action::Key { usage, down }) => Some((*usage, *down)),
            Do::Act(_)
            | Do::Pinch { .. }
            | Do::Volume { .. }
            | Do::Copy(_)
            | Do::Rotate
            | Do::Pause => None,
        })
        .collect();
    assert_eq!(
        keys,
        [
            (4, true),
            (4, false),
            (0xe1, true),
            (5, true),
            (5, false),
            (0xe1, false)
        ]
    );
    let pasted = i.act(Input::Text("\u{43f}".into())).unwrap();
    assert_eq!(pasted[0], Do::Copy("\u{43f}".into()));
    assert_eq!(pasted.len(), 5);
}

#[test]
fn buttons_are_pressed_and_released_and_back_is_refused() {
    let mut i = Ios::default();
    for b in [
        Button::Home,
        Button::Lock,
        Button::VolumeUp,
        Button::VolumeDown,
    ] {
        assert_eq!(i.act(Input::Button(b)).unwrap().len(), 3);
    }
    assert_eq!(i.act(Input::Button(Button::Rotate)).unwrap(), [Do::Rotate]);
    assert!(i.act(Input::Button(Button::Back)).is_err());
    assert!(i.act(press(true, "LaunchMail")).is_err());
}
