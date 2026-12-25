//! The keys of a keyboard as a browser names them (`KeyboardEvent.code`), for the live screen's
//! input (docs/CONTRACT.md T68): each key's usage on the USB HID keyboard page, which an iPhone
//! twin takes, and its keysym on a US keyboard, which a screen (T33) takes. It is the key that is
//! named, not what it types: the guest's own layout decides that.

use crate::keys::Keymap;

/// The keys that are not a letter, a digit or F1 to F12: name, usage, keysym.
const KEYS: &[(&str, u32, u32)] = &[
    ("Enter", 0x28, 0xff0d),
    ("Escape", 0x29, 0xff1b),
    ("Backspace", 0x2a, 0xff08),
    ("Tab", 0x2b, 0xff09),
    ("Space", 0x2c, 0x20),
    ("Minus", 0x2d, 0x2d),
    ("Equal", 0x2e, 0x3d),
    ("BracketLeft", 0x2f, 0x5b),
    ("BracketRight", 0x30, 0x5d),
    ("Backslash", 0x31, 0x5c),
    ("Semicolon", 0x33, 0x3b),
    ("Quote", 0x34, 0x27),
    ("Backquote", 0x35, 0x60),
    ("Comma", 0x36, 0x2c),
    ("Period", 0x37, 0x2e),
    ("Slash", 0x38, 0x2f),
    ("CapsLock", 0x39, 0xffe5),
    ("Insert", 0x49, 0xff63),
    ("Home", 0x4a, 0xff50),
    ("PageUp", 0x4b, 0xff55),
    ("Delete", 0x4c, 0xffff),
    ("End", 0x4d, 0xff57),
    ("PageDown", 0x4e, 0xff56),
    ("ArrowRight", 0x4f, 0xff53),
    ("ArrowLeft", 0x50, 0xff51),
    ("ArrowDown", 0x51, 0xff54),
    ("ArrowUp", 0x52, 0xff52),
    ("NumpadDivide", 0x54, 0x2f),
    ("NumpadMultiply", 0x55, 0x2a),
    ("NumpadSubtract", 0x56, 0x2d),
    ("NumpadAdd", 0x57, 0x2b),
    ("NumpadEnter", 0x58, 0xff0d),
    ("NumpadDecimal", 0x63, 0x2e),
    ("IntlBackslash", 0x64, 0x5c),
    ("ControlLeft", 0xe0, 0xffe3),
    ("ShiftLeft", 0xe1, 0xffe1),
    ("AltLeft", 0xe2, 0xffe9),
    ("MetaLeft", 0xe3, 0xffeb),
    ("ControlRight", 0xe4, 0xffe4),
    ("ShiftRight", 0xe5, 0xffe2),
    ("AltRight", 0xe6, 0xffea),
    ("MetaRight", 0xe7, 0xffec),
];

/// The one character `code` ends with after `prefix`, when it is one of `from..=to`.
fn last(code: &str, prefix: &str, from: u8, to: u8) -> Option<u8> {
    match code.strip_prefix(prefix)?.as_bytes() {
        [c] if (from..=to).contains(c) => Some(*c),
        _ => None,
    }
}

/// A digit's usage, the row's or the pad's, from that of its `1`: the zero comes after the nine.
fn digit(one: u32, c: u8) -> u32 {
    one + if c == b'0' { 9 } else { u32::from(c - b'1') }
}

/// A key's usage and keysym, or none for a key neither side has.
fn key(code: &str) -> Option<(u32, u32)> {
    if let Some((_, usage, sym)) = KEYS.iter().find(|(name, ..)| *name == code) {
        return Some((*usage, *sym));
    }
    if let Some(c) = last(code, "Key", b'A', b'Z') {
        return Some((
            0x04 + u32::from(c - b'A'),
            u32::from(c.to_ascii_lowercase()),
        ));
    }
    if let Some(c) = last(code, "Digit", b'0', b'9') {
        return Some((digit(0x1e, c), u32::from(c)));
    }
    if let Some(c) = last(code, "Numpad", b'0', b'9') {
        return Some((digit(0x59, c), u32::from(c)));
    }
    let n: u32 = code.strip_prefix('F')?.parse().ok()?;
    (1..=12)
        .contains(&n)
        .then_some((0x3a + n - 1, 0xffbe + n - 1))
}

/// The key's usage on the USB HID keyboard page.
#[must_use]
pub fn usage(code: &str) -> Option<u32> {
    key(code).map(|(usage, _)| usage)
}

/// The key's keysym for a screen that reads modifiers as `keymap` does.
#[must_use]
pub fn keysym(code: &str, keymap: Keymap) -> Option<u32> {
    match (code, keymap) {
        ("MetaLeft" | "MetaRight", Keymap::AppleVirtualization) => Some(keymap.command()),
        ("AltLeft" | "AltRight", Keymap::AppleVirtualization) => Some(keymap.option()),
        _ => key(code).map(|(_, sym)| sym),
    }
}

#[cfg(test)]
#[path = "view_keys_tests.rs"]
mod tests;
