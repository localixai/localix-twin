//! A viewer's input as an iPhone twin takes it (docs/CONTRACT.md T61, T68): one finger or two, the
//! wheel's finger, the keys of a hardware keyboard and the device's buttons. It remembers what is
//! held, so a viewer that leaves lets go of it.

use crate::code::{Code, Failure};
use crate::keys::{Keymap, type_text};
use crate::sim_input::{self, Action, HOME, LOCK};
use crate::view_keys;
use crate::view_touch::{Dot, Wheel, share};
use crate::view_wire::{Button, Input, Phase, Pointer};
use std::collections::BTreeSet;

/// The keyboard page's left Command and V: what pastes.
const COMMAND: u32 = 0xe3;
const V: u32 = 0x19;

/// One thing to do to the device.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// Input as the screen's own client gives it.
    Act(Action),
    /// Two fingers at once.
    Pinch {
        /// The first.
        a: (f64, f64),
        /// The second.
        b: (f64, f64),
        /// Their phase.
        phase: sim_input::Phase,
    },
    /// Louder or quieter, pressed or released.
    Volume {
        /// Louder.
        up: bool,
        /// Pressed.
        down: bool,
    },
    /// The text goes on the device's clipboard.
    Copy(String),
    /// The device is turned on its side, or back.
    Rotate,
    /// A moment for the device to read a press as one.
    Pause,
}

/// One viewer's fingers and keys.
#[derive(Clone, Debug, Default)]
pub struct Ios {
    fingers: [Option<(f64, f64)>; 2],
    wheel: Wheel,
    keys: BTreeSet<u32>,
}

const fn phase(p: Phase) -> sim_input::Phase {
    match p {
        Phase::Down => sim_input::Phase::Down,
        Phase::Move | Phase::Hover => sim_input::Phase::Move,
        Phase::Up => sim_input::Phase::Up,
    }
}

const fn touch(p: Phase, (x, y): (f64, f64)) -> Do {
    Do::Act(Action::Touch {
        x,
        y,
        phase: phase(p),
    })
}

fn dot(d: Dot) -> Do {
    touch(d.phase, (d.x, d.y))
}

fn key(usage: u32, down: bool) -> Do {
    Do::Act(Action::Key { usage, down })
}

fn press(button: Do, release: Do) -> Vec<Do> {
    vec![button, Do::Pause, release]
}

fn hardware(code: u32) -> Vec<Do> {
    let b = |down| Do::Act(Action::Button { code, down });
    press(b(true), b(false))
}

impl Ios {
    /// What `input` does.
    ///
    /// # Errors
    /// `unsupported` for what an iPhone has no part for.
    pub fn act(&mut self, input: Input) -> Result<Vec<Do>, Failure> {
        match input {
            Input::Pointer(p) => Ok(self.pointer(p)),
            Input::Scroll(s) => Ok(if self.fingers.iter().any(Option::is_some) {
                Vec::new()
            } else {
                self.wheel.turn(s).into_iter().map(dot).collect()
            }),
            Input::Press(p) => {
                let usage = view_keys::usage(&p.code)
                    .ok_or_else(|| no(&format!("an iPhone's keyboard has no key {:?}", p.code)))?;
                // A key held down comes again and again from a browser; the device repeats it.
                let news = if p.down {
                    self.keys.insert(usage)
                } else {
                    self.keys.remove(&usage)
                };
                Ok(news.then(|| key(usage, p.down)).into_iter().collect())
            }
            Input::Text(t) => Ok(text(t)),
            Input::Button(b) => button(b),
        }
    }

    fn pointer(&mut self, p: Pointer) -> Vec<Do> {
        let Some(n) = usize::try_from(p.id).ok().filter(|n| *n < 2) else {
            return Vec::new();
        };
        let at = (share(p.x), share(p.y));
        let mut out: Vec<Do> = Vec::new();
        let held = self.fingers.get(n).copied().flatten().is_some();
        match p.phase {
            // A mouse's other buttons are no finger.
            Phase::Down if held || p.button != 0 => return out,
            Phase::Down => out.extend(self.wheel.rest().map(dot)),
            Phase::Move | Phase::Up if !held => return out,
            Phase::Hover => return out,
            Phase::Move | Phase::Up => {}
        }
        if let Some(f) = self.fingers.get_mut(n) {
            *f = Some(at);
        }
        match self.fingers {
            [Some(a), Some(b)] => {
                out.push(Do::Pinch {
                    a,
                    b,
                    phase: phase(p.phase),
                });
                // The device lifts both at once, so the one still down is no longer followed.
                if p.phase == Phase::Up {
                    self.fingers = [None, None];
                }
            }
            _ => {
                out.push(touch(p.phase, at));
                if p.phase == Phase::Up {
                    self.fingers = [None, None];
                }
            }
        }
        out
    }

    /// Whether the wheel's finger touches: it lifts at the next [`Ios::rest`].
    #[must_use]
    pub const fn resting(&self) -> bool {
        self.wheel.touches()
    }

    /// The wheel has stood still for a moment.
    pub fn rest(&mut self) -> Vec<Do> {
        self.wheel.rest().map(dot).into_iter().collect()
    }

    /// The viewer leaves: everything it holds is let go.
    pub fn leave(&mut self) -> Vec<Do> {
        let mut out = self.rest();
        match std::mem::take(&mut self.fingers) {
            [Some(a), Some(b)] => out.push(Do::Pinch {
                a,
                b,
                phase: sim_input::Phase::Up,
            }),
            [Some(at), None] | [None, Some(at)] => out.push(touch(Phase::Up, at)),
            [None, None] => {}
        }
        out.extend(
            std::mem::take(&mut self.keys)
                .into_iter()
                .map(|usage| key(usage, false)),
        );
        out
    }
}

fn no(why: &str) -> Failure {
    Failure::new(Code::Unsupported, why)
}

/// Typed key by key where a US keyboard has every character, else pasted.
fn text(t: String) -> Vec<Do> {
    if Keymap::IosSimulator.can_type(&t).is_ok() {
        return type_text(&t)
            .into_iter()
            // Shift goes with each character that needs it, as `sim_input::key` presses it.
            .filter(|e| e.sym != 0xffe1)
            .flat_map(|e| sim_input::key(e.down, e.sym))
            .map(Do::Act)
            .collect();
    }
    vec![
        Do::Copy(t),
        key(COMMAND, true),
        key(V, true),
        key(V, false),
        key(COMMAND, false),
    ]
}

fn button(b: Button) -> Result<Vec<Do>, Failure> {
    let volume = |up| {
        press(
            Do::Volume { up, down: true },
            Do::Volume { up, down: false },
        )
    };
    match b {
        Button::Home => Ok(hardware(HOME)),
        Button::Lock => Ok(hardware(LOCK)),
        Button::Recents => Ok([hardware(HOME), vec![Do::Pause], hardware(HOME)].concat()),
        Button::VolumeUp => Ok(volume(true)),
        Button::VolumeDown => Ok(volume(false)),
        Button::Rotate => Ok(vec![Do::Rotate]),
        Button::Back => Err(no("an iPhone has no back button")),
    }
}

#[cfg(test)]
#[path = "view_ios_tests.rs"]
mod tests;
