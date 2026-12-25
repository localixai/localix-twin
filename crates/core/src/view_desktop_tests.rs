//! Tests of a viewer's input on a computer's screen.

use super::{Desktop, Do};
use crate::keys::{KeyEvent, Keymap};
use crate::pointer::PointerEvent;
use crate::view_wire::{Button, Input, Phase, Pointer, Press, Scroll};

const SCREEN: (u32, u32) = (1001, 501);

fn at(phase: Phase, button: i64) -> Input {
    Input::Pointer(Pointer {
        id: 0,
        phase,
        x: 0.5,
        y: 0.5,
        button,
    })
}

fn point(mask: u8) -> Vec<Do> {
    vec![Do::Point(vec![PointerEvent {
        mask,
        x: 500,
        y: 250,
    }])]
}

fn wheel(dy: f64) -> Input {
    Input::Scroll(Scroll {
        x: 0.5,
        y: 0.5,
        dx: 0.0,
        dy,
    })
}

#[test]
fn buttons_are_held_apart_and_let_go_with_the_viewer() {
    let mut d = Desktop::new(Keymap::X11);
    assert_eq!(d.act(at(Phase::Hover, 0), SCREEN).unwrap(), point(0));
    assert_eq!(d.act(at(Phase::Down, 2), SCREEN).unwrap(), point(4));
    assert_eq!(d.act(at(Phase::Down, 0), SCREEN).unwrap(), point(5));
    assert_eq!(d.act(at(Phase::Up, 2), SCREEN).unwrap(), point(1));
    assert_eq!(d.leave(), point(0));
    assert_eq!(d.leave(), []);
}

#[test]
fn a_trackpads_small_turns_add_up_to_notches() {
    let mut d = Desktop::new(Keymap::X11);
    let notches = |done: Vec<Do>| match &done[..] {
        [] => 0,
        [Do::Point(p)] => p.iter().filter(|e| e.mask & 16 != 0).count(),
        other => panic!("{other:?}"),
    };
    let sum: usize = (0..20)
        .map(|_| notches(d.act(wheel(0.01), SCREEN).unwrap()))
        .sum();
    assert_eq!(sum, 5, "a fifth of the screen");
    assert_eq!(d.act(wheel(f64::NAN), SCREEN).unwrap(), []);
    let far = notches(d.act(wheel(100.0), SCREEN).unwrap());
    assert_eq!(far, 10, "one turn never floods the guest");
}

#[test]
fn a_key_is_pressed_once_however_often_the_browser_says_it() {
    let mut d = Desktop::new(Keymap::AppleVirtualization);
    let press = |down| {
        Input::Press(Press {
            down,
            code: "MetaLeft".into(),
            key: "Meta".into(),
        })
    };
    let key = |down| vec![Do::Keys(vec![KeyEvent { down, sym: 0xffe9 }])];
    assert_eq!(d.act(press(true), SCREEN).unwrap(), key(true));
    assert_eq!(d.act(press(true), SCREEN).unwrap(), []);
    assert_eq!(d.leave(), key(false));
    assert_eq!(d.act(press(false), SCREEN).unwrap(), []);
}

#[test]
fn a_computer_has_no_phones_buttons() {
    let mut d = Desktop::new(Keymap::X11);
    assert!(d.act(Input::Button(Button::Home), SCREEN).is_err());
}
