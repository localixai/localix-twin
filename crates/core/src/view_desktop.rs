//! A viewer's input as a `vz` twin's screen takes it (docs/CONTRACT.md T33, T68): the pointer with
//! its buttons, the wheel in notches, and keys as a US keyboard's keysyms, which the guest's own
//! layout reads. It remembers what is held, so a viewer that leaves lets go of it.

use crate::code::{Code, Failure};
use crate::geometry::to_u32;
use crate::keys::{KeyEvent, Keymap, type_text};
use crate::pointer::{self, PointerEvent};
use crate::view_keys;
use crate::view_touch::share;
use crate::view_wire::{Input, Phase, Pointer, Press, Scroll};
use std::collections::BTreeSet;

/// How much of the screen's height one notch of the wheel scrolls, about three lines of text.
const NOTCH: f64 = 0.04;
/// The most notches one turn makes.
const MOST: f64 = 10.0;

/// One thing to send to the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Do {
    /// The pointer.
    Point(Vec<PointerEvent>),
    /// Keys, no faster than the screen takes them.
    Keys(Vec<KeyEvent>),
}

/// One viewer's pointer and keys.
#[derive(Clone, Debug)]
pub struct Desktop {
    keymap: Keymap,
    mask: u8,
    at: (u16, u16),
    /// What of a notch the wheel has turned, across and down.
    turned: (f64, f64),
    keys: BTreeSet<u32>,
}

fn pixel(v: f64, side: u32) -> u16 {
    let last = side.saturating_sub(1);
    let at = to_u32((share(v) * f64::from(last)).round()).min(last);
    u16::try_from(at).unwrap_or(u16::MAX)
}

/// The whole notches in `left` and `more` of the screen together; what remains stays in `left`.
fn notches(left: &mut f64, more: f64) -> i32 {
    let more = if more.is_finite() { more / NOTCH } else { 0.0 };
    // Turned back, the wheel answers at once.
    if *left * more < 0.0 {
        *left = 0.0;
    }
    let sum = (*left + more).clamp(-MOST, MOST);
    let whole = sum.trunc();
    *left = sum - whole;
    let n = i32::try_from(to_u32(whole.abs())).unwrap_or(0);
    if whole < 0.0 { -n } else { n }
}

impl Desktop {
    /// The pointer and keys of a viewer of a screen that reads modifiers as `keymap` does.
    #[must_use]
    pub const fn new(keymap: Keymap) -> Self {
        Self {
            keymap,
            mask: 0,
            at: (0, 0),
            turned: (0.0, 0.0),
            keys: BTreeSet::new(),
        }
    }

    /// What `input` does on a screen of `size` pixels.
    ///
    /// # Errors
    /// `unsupported` for a phone's button, or a key no keyboard has.
    pub fn act(&mut self, input: Input, size: (u32, u32)) -> Result<Vec<Do>, Failure> {
        match input {
            Input::Pointer(p) => Ok(self.pointer(p, size)),
            Input::Scroll(s) => Ok(self.scroll(s, size)),
            Input::Press(p) => self.press(&p),
            Input::Text(t) => Ok(vec![Do::Keys(type_text(&t))]),
            Input::Button(_) => Err(no("a computer has none of a phone's buttons")),
        }
    }

    fn pointer(&mut self, p: Pointer, size: (u32, u32)) -> Vec<Do> {
        // One mouse: a second finger is none.
        if p.id != 0 {
            return Vec::new();
        }
        let button = match p.button {
            0 => 1,
            1 => 2,
            2 => 4,
            _ => 0,
        };
        match p.phase {
            Phase::Down => self.mask |= button,
            Phase::Up => self.mask &= !button,
            Phase::Move | Phase::Hover => {}
        }
        self.at = (pixel(p.x, size.0), pixel(p.y, size.1));
        vec![Do::Point(vec![self.now()])]
    }

    const fn now(&self) -> PointerEvent {
        PointerEvent {
            mask: self.mask,
            x: self.at.0,
            y: self.at.1,
        }
    }

    fn scroll(&mut self, s: Scroll, size: (u32, u32)) -> Vec<Do> {
        let down = notches(&mut self.turned.1, s.dy);
        let right = notches(&mut self.turned.0, s.dx);
        if (down, right) == (0, 0) {
            return Vec::new();
        }
        self.at = (pixel(s.x, size.0), pixel(s.y, size.1));
        let mask = self.mask;
        let turned = pointer::scroll(self.at.0, self.at.1, down, right)
            .into_iter()
            .map(|e| PointerEvent {
                mask: e.mask | mask,
                ..e
            });
        vec![Do::Point(turned.collect())]
    }

    fn press(&mut self, p: &Press) -> Result<Vec<Do>, Failure> {
        let sym = view_keys::keysym(&p.code, self.keymap)
            .ok_or_else(|| no(&format!("a keyboard has no key {:?}", p.code)))?;
        // A browser says a key held down again and again; the guest repeats it by itself.
        let news = if p.down {
            self.keys.insert(sym)
        } else {
            self.keys.remove(&sym)
        };
        let event = KeyEvent { down: p.down, sym };
        Ok(news.then(|| Do::Keys(vec![event])).into_iter().collect())
    }

    /// The viewer leaves: everything it holds is let go.
    pub fn leave(&mut self) -> Vec<Do> {
        let mut out = Vec::new();
        if self.mask != 0 {
            self.mask = 0;
            out.push(Do::Point(vec![self.now()]));
        }
        let keys: Vec<KeyEvent> = std::mem::take(&mut self.keys)
            .into_iter()
            .map(|sym| KeyEvent { down: false, sym })
            .collect();
        if !keys.is_empty() {
            out.push(Do::Keys(keys));
        }
        out
    }
}

fn no(why: &str) -> Failure {
    Failure::new(Code::Unsupported, why)
}

#[cfg(test)]
#[path = "view_desktop_tests.rs"]
mod tests;
