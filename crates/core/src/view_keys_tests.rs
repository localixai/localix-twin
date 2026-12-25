//! Tests of the browser's key names against the two pages they are read into.

use super::{KEYS, keysym, usage};
use crate::keys::Keymap;

#[test]
fn a_key_is_the_same_key_on_both_pages() {
    for (code, u, sym) in [
        ("KeyA", 0x04, 0x61),
        ("KeyZ", 0x1d, 0x7a),
        ("Digit1", 0x1e, 0x31),
        ("Digit0", 0x27, 0x30),
        ("Numpad1", 0x59, 0x31),
        ("Numpad0", 0x62, 0x30),
        ("F1", 0x3a, 0xffbe),
        ("F12", 0x45, 0xffc9),
        ("Semicolon", 0x33, 0x3b),
        ("ArrowUp", 0x52, 0xff52),
        ("ShiftLeft", 0xe1, 0xffe1),
    ] {
        assert_eq!(usage(code), Some(u), "{code}");
        assert_eq!(keysym(code, Keymap::X11), Some(sym), "{code}");
    }
}

#[test]
fn a_mac_guest_hears_command_and_option_as_its_screen_reads_them() {
    let mac = Keymap::AppleVirtualization;
    assert_eq!(keysym("MetaLeft", mac), Some(0xffe9));
    assert_eq!(keysym("AltRight", mac), Some(0xffe7));
    assert_eq!(keysym("KeyC", mac), Some(0x63));
    assert_eq!(keysym("MetaLeft", Keymap::X11), Some(0xffeb));
}

#[test]
fn what_no_keyboard_has_is_nothing() {
    for code in [
        "",
        "Unidentified",
        "F13",
        "F0",
        "F",
        "KeyAB",
        "Digit",
        "Keya",
        "Fn",
        "KeyÅ",
    ] {
        assert_eq!(usage(code), None, "{code:?}");
    }
}

#[test]
fn no_two_keys_share_a_usage() {
    let mut all: Vec<u32> = KEYS.iter().map(|(_, u, _)| *u).collect();
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), KEYS.len());
}
