//! Typing and chords.

use super::{KeyEvent, Keymap, chord, type_text};

fn downs(events: &[KeyEvent]) -> Vec<u32> {
    events.iter().filter(|e| e.down).map(|e| e.sym).collect()
}

#[test]
fn shift_is_held_for_shifted_characters_only() {
    assert_eq!(downs(&type_text("a")), vec![0x61]);
    assert_eq!(downs(&type_text("A")), vec![0xffe1, 0x41]);
    assert_eq!(downs(&type_text(">")), vec![0xffe1, 0x3e]);
    assert_eq!(downs(&type_text("\n\t")), vec![0xff0d, 0xff09]);
    assert_eq!(downs(&type_text("\u{436}")), vec![0x0100_0436]);
}

#[test]
fn every_press_is_released() {
    let ev = type_text("Hello, World!");
    assert_eq!(
        ev.iter().filter(|e| e.down).count(),
        ev.iter().filter(|e| !e.down).count()
    );
}

#[test]
fn chords() {
    let x11 = Keymap::X11;
    assert_eq!(
        downs(&chord("cmd+shift+4", x11).unwrap()),
        vec![0xffeb, 0xffe1, 0x34]
    );
    assert_eq!(downs(&chord("f5", x11).unwrap()), vec![0xffc2]);
    assert_eq!(
        downs(&chord("option+left", x11).unwrap()),
        vec![0xffe9, 0xff51]
    );
    assert!(chord("cmd+banana", x11).is_err());
    assert!(chord("hyper+t", x11).is_err());
}

#[test]
fn a_modifier_alone_is_pressed_and_released() {
    let events = chord("cmd", Keymap::X11).unwrap();
    assert_eq!(downs(&events), vec![0xffeb]);
    assert_eq!(events.len(), 2);
    assert_eq!(downs(&chord("shift", Keymap::X11).unwrap()), vec![0xffe1]);
}

#[test]
fn the_apple_screen_reads_alt_as_command() {
    let apple = Keymap::for_desktop("Virtualization");
    assert_eq!(downs(&chord("cmd+n", apple).unwrap()), vec![0xffe9, 0x6e]);
    assert_eq!(downs(&chord("alt+n", apple).unwrap()), vec![0xffe7, 0x6e]);
    assert_eq!(Keymap::for_desktop("fake twin"), Keymap::X11);
}
