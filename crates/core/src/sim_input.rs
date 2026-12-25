//! An iOS twin's input (docs/CONTRACT.md T61): what a screen client's pointer and keys become on
//! an iOS Simulator device. The left button is one finger, its position a fraction of the screen;
//! a key is a key of the USB HID keyboard page, with Shift pressed around it where the character
//! needs it on a US keyboard; the home and power keys are the device's home and lock buttons. A
//! keysym with no key on that keyboard becomes nothing; twin's own client refuses such text before
//! it is sent (`keys::Keymap::can_type`).

/// The left button's bit of a pointer event.
const LEFT: u8 = 1;
/// The keyboard page's left Shift.
const SHIFT: u32 = 0xe1;
/// The device's home button.
pub const HOME: u32 = 0;
/// The device's lock button.
pub const LOCK: u32 = 1;

/// A finger's phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// It touches.
    Down,
    /// It moves while touching.
    Move,
    /// It lifts.
    Up,
}

/// One thing sent to the device.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// A finger at `x`, `y`, each 0 to 1 of the screen from its top left corner.
    Touch {
        /// Across.
        x: f64,
        /// Down.
        y: f64,
        /// Its phase.
        phase: Phase,
    },
    /// A key of the keyboard page pressed or released.
    Key {
        /// Its usage.
        usage: u32,
        /// Pressed.
        down: bool,
    },
    /// A hardware button pressed or released.
    Button {
        /// [`HOME`] or [`LOCK`].
        code: u32,
        /// Pressed.
        down: bool,
    },
}

fn fraction(v: u16, side: u16) -> f64 {
    if side <= 1 {
        return 0.0;
    }
    (f64::from(v) / f64::from(side - 1)).clamp(0.0, 1.0)
}

/// One client's finger: whether it touches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Finger {
    held: bool,
}

impl Finger {
    /// What a pointer event at `x`, `y` with buttons `mask` becomes on a `width` by `height`
    /// screen. The wheel has no finger and becomes nothing.
    pub fn event(&mut self, mask: u8, x: u16, y: u16, (width, height): (u16, u16)) -> Vec<Action> {
        let down = mask & LEFT != 0;
        let phase = match (self.held, down) {
            (false, false) => return Vec::new(),
            (false, true) => Phase::Down,
            (true, true) => Phase::Move,
            (true, false) => Phase::Up,
        };
        self.held = down;
        vec![Action::Touch {
            x: fraction(x, width),
            y: fraction(y, height),
            phase,
        }]
    }
}

/// The usage of an unshifted character on a US keyboard, and whether it needs Shift.
fn character(c: u8) -> Option<(u32, bool)> {
    const SHIFTED: &[u8] = b")!@#$%^&*(";
    let plain = |u: u32| Some((u, false));
    let shifted = |u: u32| Some((u, true));
    match c {
        b'a'..=b'z' => plain(0x04 + u32::from(c - b'a')),
        b'A'..=b'Z' => shifted(0x04 + u32::from(c - b'A')),
        b'1'..=b'9' => plain(0x1e + u32::from(c - b'1')),
        b'0' => plain(0x27),
        b' ' => plain(0x2c),
        b'-' => plain(0x2d),
        b'_' => shifted(0x2d),
        b'=' => plain(0x2e),
        b'+' => shifted(0x2e),
        b'[' => plain(0x2f),
        b'{' => shifted(0x2f),
        b']' => plain(0x30),
        b'}' => shifted(0x30),
        b'\\' => plain(0x31),
        b'|' => shifted(0x31),
        b';' => plain(0x33),
        b':' => shifted(0x33),
        b'\'' => plain(0x34),
        b'"' => shifted(0x34),
        b'`' => plain(0x35),
        b'~' => shifted(0x35),
        b',' => plain(0x36),
        b'<' => shifted(0x36),
        b'.' => plain(0x37),
        b'>' => shifted(0x37),
        b'/' => plain(0x38),
        b'?' => shifted(0x38),
        _ => SHIFTED.iter().position(|&s| s == c).and_then(|i| {
            shifted(if i == 0 {
                0x27
            } else {
                0x1d + u32::try_from(i).ok()?
            })
        }),
    }
}

/// The usage of a keysym that names a key rather than a character.
fn special(sym: u32) -> Option<u32> {
    Some(match sym {
        0xff0d | 0xff8d => 0x28,
        0xff1b => 0x29,
        0xff08 => 0x2a,
        0xff09 => 0x2b,
        0xffff => 0x4c,
        0xff50 => 0x4a,
        0xff57 => 0x4d,
        0xff55 => 0x4b,
        0xff56 => 0x4e,
        0xff53 => 0x4f,
        0xff51 => 0x50,
        0xff54 => 0x51,
        0xff52 => 0x52,
        0xffbe..=0xffc9 => 0x3a + (sym - 0xffbe),
        0xffe1 => 0xe1,
        0xffe2 => 0xe5,
        0xffe3 => 0xe0,
        0xffe4 => 0xe4,
        0xffe9 | 0xffe7 => 0xe2,
        0xffea | 0xffe8 => 0xe6,
        0xffeb => 0xe3,
        0xffec => 0xe7,
        _ => return None,
    })
}

/// What keysym `sym` pressed or released becomes; nothing for a key the device has not.
#[must_use]
pub fn key(down: bool, sym: u32) -> Vec<Action> {
    let button = match sym {
        0x1008_ff18 => Some(HOME),
        0x1008_ff2a => Some(LOCK),
        _ => None,
    };
    if let Some(code) = button {
        return vec![Action::Button { code, down }];
    }
    if let Some(usage) = special(sym) {
        return vec![Action::Key { usage, down }];
    }
    let Some((usage, shift)) = u8::try_from(sym).ok().and_then(character) else {
        return Vec::new();
    };
    let k = Action::Key { usage, down };
    let s = Action::Key { usage: SHIFT, down };
    match (shift, down) {
        (false, _) => vec![k],
        (true, true) => vec![s, k],
        (true, false) => vec![k, s],
    }
}

#[cfg(test)]
#[path = "sim_input_tests.rs"]
mod tests;
