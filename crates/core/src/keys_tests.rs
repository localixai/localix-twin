//! Typing and chords.

use super::{ANDROID_SCREEN, IOS_SCREEN, KeyEvent, Keymap, chord, type_text};
use crate::code::Code;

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

#[test]
fn screens_that_drop_keys_sent_at_once_get_time_between_them() {
    assert_eq!(Keymap::for_desktop("Virtualization").gap_us(), 2000);
    assert_eq!(Keymap::for_desktop(ANDROID_SCREEN).gap_us(), 10_000);
    assert_eq!(Keymap::for_desktop("QEMU").gap_us(), 0);
}

#[test]
fn an_android_screen_reads_modifiers_as_x11_does() {
    let on = |k| chord("cmd+alt+a", k).unwrap();
    assert_eq!(on(Keymap::AndroidEmulator), on(Keymap::X11));
}

#[test]
fn an_iphone_screen_refuses_text_its_keyboard_lacks() {
    let phone = Keymap::for_desktop(IOS_SCREEN);
    let all: String = (' '..='~').chain(['\n', '\t']).collect();
    assert_eq!(phone.can_type(&all), Ok(()));
    for text in ["a\u{44f}", "Gr\u{fc}\u{df}e", "\u{1f600}", "a\u{8}"] {
        assert_eq!(phone.can_type(text).unwrap_err().code, Code::Unsupported);
    }
    let said = phone.can_type("a\u{44f}\u{fc}").unwrap_err().message;
    assert!(said.contains("'\u{44f}'"), "the first one is named: {said}");
    assert_eq!(phone.gap_us(), 0);
    for other in ["Virtualization", ANDROID_SCREEN, "QEMU"] {
        assert_eq!(Keymap::for_desktop(other).can_type("\u{44f}"), Ok(()));
    }
}
