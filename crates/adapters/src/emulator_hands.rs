//! A viewer's hands on an Android twin (docs/CONTRACT.md T60, T68): its input as events of the
//! emulator's one input stream, placed on the panel however the device is turned; text no key
//! types goes through the device's clipboard.

use crate::clock;
use crate::emulator_view::{held, laid};
use crate::grpc_curl::{Input as Stream, Service};
use crate::screen_bridge::Screen;
use crate::view_device::{Hands, on_panel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use twin_core::code::Failure;
use twin_core::emulator_wire::{self, web_key};
use twin_core::keys::{Keymap, type_text};
use twin_core::view_android::{Android, Do};
use twin_core::view_wire::{Input, Phase};
use twin_vz::Turn;

/// The longest text typed key by key; a longer one is pasted.
const TYPED: usize = 40;
/// How long the device takes to have what was put on its clipboard.
const COPIED: Duration = Duration::from_millis(150);

/// What turns the picture upright of a device turned `quarters` clockwise.
const fn turn(quarters: u8) -> Turn {
    match quarters {
        1 => Turn::Left,
        2 => Turn::Half,
        3 => Turn::Right,
        _ => Turn::None,
    }
}

/// One viewer's hands on the device.
pub(crate) struct AndroidHands {
    pub(crate) android: Android,
    pub(crate) service: Service,
    pub(crate) input: Arc<Mutex<Stream>>,
    pub(crate) screen: Arc<Screen>,
    pub(crate) wide: bool,
    pub(crate) quarters: Arc<Mutex<u8>>,
}

impl AndroidHands {
    /// The panel's pixels: touches go by the panel, however the device is turned.
    fn panel(&self) -> (u32, u32) {
        laid(self.screen.size(), self.wide)
    }

    fn send(&self, event: &[u8]) -> Result<(), Failure> {
        held(&self.input).send(event)
    }

    fn all(&self, what: Vec<Do>) -> Result<(), Failure> {
        what.into_iter().try_for_each(|d| match d {
            Do::Event(e) => self.send(&e),
            Do::Text(t) => self.text(&t),
            Do::Rotate => {
                let (method, message) = emulator_wire::hold(*held(&self.quarters) == 0);
                self.service.ask(method, &message)
            }
        })
    }

    /// Typed key by key where its keyboard has every character, else pasted: the emulator drops
    /// the characters of a text its keyboard has no key for.
    fn text(&self, t: &str) -> Result<(), Failure> {
        let plain = t.chars().all(|c| matches!(c, '\n' | '\t' | ' '..='~'));
        if plain && t.len() <= TYPED {
            let gap = Duration::from_micros(Keymap::AndroidEmulator.gap_us());
            for k in type_text(t) {
                if let Some(e) = emulator_wire::key_event(k.down, k.sym) {
                    self.send(&e)?;
                    clock::sleep_until(clock::now() + gap);
                }
            }
            return Ok(());
        }
        let (method, message) = emulator_wire::clipboard(t);
        self.service.ask(method, &message)?;
        clock::sleep_until(clock::now() + COPIED);
        for (key, down) in [
            ("Control", true),
            ("v", true),
            ("v", false),
            ("Control", false),
        ] {
            self.send(&web_key(key, down))?;
        }
        Ok(())
    }

    /// The places of `input` on the panel.
    fn placed(&self, input: Input) -> Input {
        let turn = turn(*held(&self.quarters));
        match input {
            Input::Pointer(mut p) => {
                (p.x, p.y) = on_panel(turn, (p.x, p.y));
                Input::Pointer(p)
            }
            Input::Scroll(mut s) => {
                let end = on_panel(turn, (s.x + s.dx, s.y + s.dy));
                (s.x, s.y) = on_panel(turn, (s.x, s.y));
                (s.dx, s.dy) = (end.0 - s.x, end.1 - s.y);
                Input::Scroll(s)
            }
            other @ (Input::Press(_) | Input::Text(_) | Input::Button(_)) => other,
        }
    }
}

impl Hands for AndroidHands {
    fn act(&mut self, input: Input) -> Result<(), Failure> {
        // What the emulator would only be told of a pointer nobody holds is not said.
        if matches!(&input, Input::Pointer(p) if p.phase == Phase::Hover) {
            return Ok(());
        }
        let what = self.android.act(self.placed(input), self.panel())?;
        self.all(what)
    }

    fn resting(&self) -> bool {
        self.android.resting()
    }

    fn rest(&mut self) -> Result<(), Failure> {
        let panel = self.panel();
        let what = self.android.rest(panel);
        self.all(what)
    }
}

impl Drop for AndroidHands {
    fn drop(&mut self) {
        let panel = self.panel();
        let what = self.android.leave(panel);
        // Nobody is left to tell.
        let _ = self.all(what);
    }
}
