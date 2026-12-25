//! Keyboard input as RFB key events (docs/CONTRACT.md T11, T13): text typed as a US layout
//! types it, Shift held for the characters that need it, and chords such as `cmd+shift+4`.
//! Keysyms are X11's, as RFB sends them. Which keysym means Command differs between screens: a
//! `Keymap` strategy, picked from the name the screen gives itself, says.

use crate::code::{Code, Failure};

/// One key going down or up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    /// Pressed (true) or released.
    pub down: bool,
    /// The X11 keysym.
    pub sym: u32,
}

const SHIFT: u32 = 0xffe1;
const CONTROL: u32 = 0xffe3;
const ALT_L: u32 = 0xffe9;
const META_L: u32 = 0xffe7;
const SUPER_L: u32 = 0xffeb;

/// How a screen reads modifier keysyms.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Keymap {
    /// X11's meaning: Super is Command (the Windows or Command key), Alt is Option.
    #[default]
    X11,
    /// Apple's Virtualization framework screen: Alt_L is Command and Meta_L is Option (seen on
    /// macOS 15 guests).
    AppleVirtualization,
    /// An Android twin's screen: X11's modifiers, and an emulator that drops keys sent at once.
    AndroidEmulator,
    /// An iPhone twin's screen: X11's modifiers, and a hardware keyboard of a US layout behind it,
    /// which drops every character it has no key for.
    IosSimulator,
}

/// The name an iPhone twin's screen gives itself.
pub const IOS_SCREEN: &str = "twin ios";
/// The name an Android twin's screen gives itself.
pub const ANDROID_SCREEN: &str = "twin android";

impl Keymap {
    /// The keymap of a screen by the desktop name it sends in its init message.
    #[must_use]
    pub fn for_desktop(name: &str) -> Self {
        match name {
            "Virtualization" => Self::AppleVirtualization,
            ANDROID_SCREEN => Self::AndroidEmulator,
            IOS_SCREEN => Self::IosSimulator,
            _ => Self::X11,
        }
    }

    /// The least time between two key events this screen takes, in microseconds; zero for a screen
    /// that queues them itself (T11). Measured idle and, for the first, with every CPU busy:
    ///
    /// - The Virtualization framework puts each key event into one USB keyboard at once. Text sent
    ///   in one piece loses letters on Linux and arrives after a later click on macOS; 1 ms keeps
    ///   it whole and in order, so 2 ms is twice what was needed.
    /// - Android's emulator drops what overflows its keyboard's queue, a long word whole; 1 ms
    ///   loses letters on an idle Mac, 5 ms still does on a busy one, 10 ms was whole.
    #[must_use]
    pub const fn gap_us(self) -> u64 {
        match self {
            Self::X11 | Self::IosSimulator => 0,
            Self::AppleVirtualization => 2000,
            Self::AndroidEmulator => 10_000,
        }
    }

    /// Whether this screen can type the whole of `text`; asked before its first key, as a dropped
    /// character leaves a damaged field and an answer that says it was typed (T11).
    ///
    /// # Errors
    /// `unsupported` naming the first character it has no key for.
    pub fn can_type(self, text: &str) -> Result<(), Failure> {
        let missing = match self {
            Self::X11 | Self::AppleVirtualization | Self::AndroidEmulator => None,
            Self::IosSimulator => text
                .chars()
                .find(|c| !matches!(c, '\n' | '\r' | '\t' | ' '..='~')),
        };
        missing.map_or(Ok(()), |c| {
            Err(Failure::new(
                Code::Unsupported,
                format!(
                    "an iPhone twin types what a US keyboard has, and {c:?} is not on it: \
                     nothing was typed"
                ),
            ))
        })
    }

    pub(crate) const fn command(self) -> u32 {
        match self {
            Self::X11 | Self::AndroidEmulator | Self::IosSimulator => SUPER_L,
            Self::AppleVirtualization => ALT_L,
        }
    }

    pub(crate) const fn option(self) -> u32 {
        match self {
            Self::X11 | Self::AndroidEmulator | Self::IosSimulator => ALT_L,
            Self::AppleVirtualization => META_L,
        }
    }
}
const RETURN: u32 = 0xff0d;
const TAB: u32 = 0xff09;

/// Characters a US layout types with Shift.
const SHIFTED: &str = "~!@#$%^&*()_+{}|:\"<>?";

/// The events that type `text`.
#[must_use]
pub fn type_text(text: &str) -> Vec<KeyEvent> {
    let mut out = Vec::with_capacity(text.len() * 2);
    for ch in text.chars() {
        let (sym, shift) = char_sym(ch);
        if shift {
            out.push(KeyEvent {
                down: true,
                sym: SHIFT,
            });
        }
        out.push(KeyEvent { down: true, sym });
        out.push(KeyEvent { down: false, sym });
        if shift {
            out.push(KeyEvent {
                down: false,
                sym: SHIFT,
            });
        }
    }
    out
}

/// A character's keysym, and whether Shift is held for it.
fn char_sym(ch: char) -> (u32, bool) {
    let cp = u32::from(ch);
    match ch {
        '\n' | '\r' => (RETURN, false),
        '\t' => (TAB, false),
        ' '..='~' => (cp, ch.is_ascii_uppercase() || SHIFTED.contains(ch)),
        '\u{a0}'..='\u{ff}' => (cp, false),
        _ => (0x0100_0000 + cp, false),
    }
}

/// The events of a chord: modifiers down in order, the key down and up, modifiers up reversed.
///
/// # Errors
/// `usage` naming an unknown key or modifier.
pub fn chord(combo: &str, keymap: Keymap) -> Result<Vec<KeyEvent>, Failure> {
    let parts: Vec<&str> = combo.split('+').map(str::trim).collect();
    let Some((key, mods)) = parts.split_last() else {
        return Err(Failure::usage("an empty key"));
    };
    let mut held = Vec::with_capacity(mods.len());
    for m in mods {
        held.push(modifier(m, keymap).ok_or_else(|| {
            Failure::usage(format!(
                "unknown modifier {m:?} in {combo:?}: cmd, ctrl, alt (option), shift"
            ))
        })?);
    }
    // A modifier alone is a key too: the Windows key opens Start.
    let sym = key_sym(key)
        .or_else(|| modifier(key, keymap))
        .ok_or_else(|| Failure::usage(format!("unknown key {key:?} in {combo:?}")))?;
    let mut out: Vec<KeyEvent> = held
        .iter()
        .map(|&sym| KeyEvent { down: true, sym })
        .collect();
    out.push(KeyEvent { down: true, sym });
    out.push(KeyEvent { down: false, sym });
    out.extend(held.iter().rev().map(|&sym| KeyEvent { down: false, sym }));
    Ok(out)
}

fn modifier(name: &str, keymap: Keymap) -> Option<u32> {
    match name.to_ascii_lowercase().as_str() {
        "cmd" | "command" | "super" | "meta" => Some(keymap.command()),
        "ctrl" | "control" => Some(CONTROL),
        "alt" | "option" | "opt" => Some(keymap.option()),
        "shift" => Some(SHIFT),
        _ => None,
    }
}

/// A named key, or a single character typed without Shift.
fn key_sym(name: &str) -> Option<u32> {
    let lower = name.to_ascii_lowercase();
    let named = match lower.as_str() {
        "return" | "enter" => Some(RETURN),
        "escape" | "esc" => Some(0xff1b),
        "tab" => Some(TAB),
        "space" => Some(0x20),
        "delete" | "backspace" => Some(0xff08),
        "forwarddelete" | "del" => Some(0xffff),
        "up" => Some(0xff52),
        "down" => Some(0xff54),
        "left" => Some(0xff51),
        "right" => Some(0xff53),
        "home" => Some(0xff50),
        "end" => Some(0xff57),
        "pageup" => Some(0xff55),
        "pagedown" => Some(0xff56),
        // Android's buttons (T60); other screens have no use for them.
        "back" => Some(0x1008_ff26),
        "gohome" => Some(0x1008_ff18),
        "power" => Some(0x1008_ff2a),
        _ => None,
    };
    if named.is_some() {
        return named;
    }
    if let Some(n) = lower.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()) {
        return (1..=20).contains(&n).then_some(0xffbe + n - 1);
    }
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_graphic() => Some(u32::from(c.to_ascii_lowercase())),
        _ => None,
    }
}

#[cfg(test)]
#[path = "keys_tests.rs"]
mod tests;
