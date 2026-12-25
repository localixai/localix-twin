//! Tests of a viewer's input on an Android twin, as the emulator's own events.

use super::{Android, Do, corner};
use crate::emulator_wire::{finger, web_key};
use crate::view_wire::{Button, Input, Phase, Pointer, Press, Scroll};

const PANEL: (u32, u32) = (1081, 2401);

fn at(id: i64, phase: Phase, x: f64) -> Input {
    Input::Pointer(Pointer {
        id,
        phase,
        x,
        y: 0.5,
        button: 0,
    })
}

fn press(down: bool, key: &str) -> Input {
    Input::Press(Press {
        down,
        code: String::new(),
        key: key.into(),
    })
}

fn touch(id: i32, x: i32, down: bool) -> Do {
    Do::Event(finger(id, x, 1200, down))
}

#[test]
fn the_glass_is_as_round_as_its_roundest_corner() {
    let said = "RoundedCorner{position=TopLeft, radius=104, center=Point(104, 104)}\n\
                RoundedCorner{position=BottomRight, radius=102, center=Point(978, 2298)}";
    assert_eq!(corner(said), 104);
    assert_eq!(corner("RoundedCorner{position=TopLeft, radius=0}"), 0);
    assert_eq!(corner(""), 0);
}

#[test]
fn fingers_keep_their_ids_and_their_pixels() {
    let mut a = Android::default();
    assert_eq!(a.act(at(0, Phase::Move, 0.5), PANEL).unwrap(), []);
    assert_eq!(
        a.act(at(0, Phase::Down, 0.5), PANEL).unwrap(),
        [touch(0, 540, true)]
    );
    assert_eq!(
        a.act(at(3, Phase::Down, 1.0), PANEL).unwrap(),
        [touch(3, 1080, true)]
    );
    assert_eq!(
        a.act(at(0, Phase::Up, 0.0), PANEL).unwrap(),
        [touch(0, 0, false)]
    );
    assert_eq!(a.leave(PANEL), [touch(3, 1080, false)]);
    assert_eq!(a.act(at(9, Phase::Down, 0.5), PANEL).unwrap(), []);
}

#[test]
fn keys_go_by_what_they_type() {
    let mut a = Android::default();
    assert_eq!(
        a.act(press(true, "Shift"), PANEL).unwrap(),
        [Do::Event(web_key("Shift", true))]
    );
    assert_eq!(
        a.act(press(true, "A"), PANEL).unwrap(),
        [Do::Event(web_key("A", true))]
    );
    assert_eq!(
        a.act(press(true, "\u{436}"), PANEL).unwrap(),
        [Do::Text("\u{436}".into())]
    );
    assert_eq!(a.act(press(false, "\u{436}"), PANEL).unwrap(), []);
    assert!(a.act(press(true, "Unidentified"), PANEL).is_err());
    assert_eq!(
        a.leave(PANEL),
        [
            Do::Event(web_key("A", false)),
            Do::Event(web_key("Shift", false))
        ]
    );
}

#[test]
fn a_wheel_is_a_finger_of_its_own() {
    let mut a = Android::default();
    let s = Scroll {
        x: 0.5,
        y: 0.5,
        dx: 0.0,
        dy: 0.25,
    };
    let done = a.act(Input::Scroll(s), PANEL).unwrap();
    assert_eq!(done[0], touch(9, 540, true));
    assert_eq!(done[1], Do::Event(finger(9, 540, 600, true)));
    assert!(a.resting());
    assert_eq!(a.rest(PANEL), [Do::Event(finger(9, 540, 600, false))]);
}

#[test]
fn every_button_is_a_key_but_the_turn() {
    let mut a = Android::default();
    assert_eq!(
        a.act(Input::Button(Button::Back), PANEL).unwrap(),
        [
            Do::Event(web_key("GoBack", true)),
            Do::Event(web_key("GoBack", false))
        ]
    );
    assert_eq!(
        a.act(Input::Button(Button::Rotate), PANEL).unwrap(),
        [Do::Rotate]
    );
}
