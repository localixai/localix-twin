//! A viewer's input as an Android twin takes it (docs/CONTRACT.md T60, T68): up to ten fingers, the
//! wheel's finger, keys by the name of what they type, and the device's buttons, as the emulator's
//! input events. It remembers what is held, so a viewer that leaves lets go of it.

use crate::code::{Code, Failure};
use crate::emulator_wire::{finger, web_key};
use crate::view_touch::{Dot, Wheel, share};
use crate::view_wire::{Button, Input, Phase, Pointer, Press};
use std::collections::{BTreeMap, BTreeSet};

/// The fingers a viewer has: the last of the emulator's ten is the wheel's.
const FINGERS: i64 = 9;
const WHEEL: i32 = 9;

/// One thing to do to the device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Do {
    /// An input event of the emulator's.
    Event(Vec<u8>),
    /// Whole text.
    Text(String),
    /// The device is turned on its side, or back.
    Rotate,
}

/// One viewer's fingers and keys.
#[derive(Clone, Debug, Default)]
pub struct Android {
    fingers: BTreeMap<i32, (f64, f64)>,
    wheel: Wheel,
    keys: BTreeSet<String>,
}

/// How round the corners of the screen's glass are, in its pixels, by what `dumpsys display` said of
/// each: the roundest, so none of the glass stays around the picture; 0 where it said none.
#[must_use]
pub fn corner(said: &str) -> u32 {
    let radius = |s: &str| s.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok();
    said.split("radius=")
        .skip(1)
        .filter_map(radius)
        .max()
        .unwrap_or(0)
}

/// A place on a panel of `side` pixels.
fn pixel(v: f64, side: u32) -> i32 {
    let last = side.saturating_sub(1);
    let at = crate::geometry::to_u32((v * f64::from(last)).round()).min(last);
    i32::try_from(at).unwrap_or(i32::MAX)
}

fn dot(id: i32, d: Dot, size: (u32, u32)) -> Do {
    let (x, y) = (pixel(d.x, size.0), pixel(d.y, size.1));
    Do::Event(finger(id, x, y, d.phase != Phase::Up))
}

/// What the emulator calls the key a browser's `key` names; none for a name of no key.
fn name(key: &str) -> Option<&str> {
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => (' '..='~').contains(&c).then_some(key),
        (Some(_), Some(_)) if !matches!(key, "Unidentified" | "Dead" | "Process") => Some(key),
        _ => None,
    }
}

impl Android {
    /// What `input` does on a panel of `size` pixels.
    ///
    /// # Errors
    /// `unsupported` for a key the device has no name for.
    pub fn act(&mut self, input: Input, size: (u32, u32)) -> Result<Vec<Do>, Failure> {
        match input {
            Input::Pointer(p) => Ok(self.pointer(p, size)),
            Input::Scroll(s) => Ok(if self.fingers.is_empty() {
                let dots = self.wheel.turn(s).into_iter();
                dots.map(|d| dot(WHEEL, d, size)).collect()
            } else {
                Vec::new()
            }),
            Input::Press(p) => self.press(p),
            Input::Text(t) => Ok(vec![Do::Text(t)]),
            Input::Button(b) => Ok(button(b)),
        }
    }

    fn press(&mut self, p: Press) -> Result<Vec<Do>, Failure> {
        if let Some(name) = name(&p.key) {
            if p.down {
                self.keys.insert(name.to_owned());
            } else {
                self.keys.remove(name);
            }
            return Ok(vec![Do::Event(web_key(name, p.down))]);
        }
        // A letter of another alphabet: no key of the emulator's types it.
        if p.key.chars().count() == 1 {
            return Ok(if p.down {
                vec![Do::Text(p.key)]
            } else {
                Vec::new()
            });
        }
        Err(Failure::new(
            Code::Unsupported,
            format!("an Android device has no key {:?} ({:?})", p.key, p.code),
        ))
    }

    fn pointer(&mut self, p: Pointer, size: (u32, u32)) -> Vec<Do> {
        let Some(id) = i32::try_from(p.id)
            .ok()
            .filter(|_| (0..FINGERS).contains(&p.id))
        else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let (x, y) = (share(p.x), share(p.y));
        let held = self.fingers.contains_key(&id);
        match p.phase {
            Phase::Down if held || p.button != 0 => return out,
            Phase::Down => {
                out.extend(self.rest(size));
                self.fingers.insert(id, (x, y));
            }
            Phase::Move if held => {
                self.fingers.insert(id, (x, y));
            }
            Phase::Up if held => {
                self.fingers.remove(&id);
            }
            Phase::Move | Phase::Up | Phase::Hover => return out,
        }
        let phase = p.phase;
        out.push(dot(id, Dot { phase, x, y }, size));
        out
    }

    /// Whether the wheel's finger touches: it lifts at the next [`Android::rest`].
    #[must_use]
    pub const fn resting(&self) -> bool {
        self.wheel.touches()
    }

    /// The wheel has stood still for a moment.
    pub fn rest(&mut self, size: (u32, u32)) -> Vec<Do> {
        let up = self.wheel.rest();
        up.map(|d| dot(WHEEL, d, size)).into_iter().collect()
    }

    /// The viewer leaves: everything it holds is let go.
    pub fn leave(&mut self, size: (u32, u32)) -> Vec<Do> {
        let mut out = self.rest(size);
        for (id, (x, y)) in std::mem::take(&mut self.fingers) {
            let phase = Phase::Up;
            out.push(dot(id, Dot { phase, x, y }, size));
        }
        for name in std::mem::take(&mut self.keys) {
            out.push(Do::Event(web_key(&name, false)));
        }
        out
    }
}

fn button(b: Button) -> Vec<Do> {
    let name = match b {
        Button::Home => "GoHome",
        Button::Back => "GoBack",
        Button::Recents => "AppSwitch",
        Button::Lock => "Power",
        Button::VolumeUp => "AudioVolumeUp",
        Button::VolumeDown => "AudioVolumeDown",
        Button::Rotate => return vec![Do::Rotate],
    };
    vec![
        Do::Event(web_key(name, true)),
        Do::Event(web_key(name, false)),
    ]
}

#[cfg(test)]
#[path = "view_android_tests.rs"]
mod tests;
