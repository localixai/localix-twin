//! What a live screen needs of a device (docs/CONTRACT.md T68), whichever engine runs it: to be
//! watched, to give its newest picture, and to take a viewer's input, which is done here as it
//! comes.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;
use twin_core::code::Failure;
use twin_core::view_flow::Flow;
use twin_core::view_wire::{Input, Phase};
use twin_vz::{Picture, Turn};

/// How long a wheel stands still before its finger lifts.
const RESTS: Duration = Duration::from_millis(90);

/// Hears that the device's screen changed, with when, in ms since the Unix epoch.
pub type Changed = Arc<dyn Fn(f64) + Send + Sync>;

/// A picture to encode and the device's own size, both upright.
pub struct Shot {
    /// The picture, as large as the device's or smaller.
    pub picture: Picture,
    /// The device's pixels.
    pub screen: (u32, u32),
}

/// A device being watched; dropped, the device is asked for nothing more.
pub trait Watch: Send {
    /// The newest picture, or none while the device has yet to make one: it then says it changed.
    ///
    /// # Errors
    /// When the device has none to give any more.
    fn picture(&mut self, flow: &Flow) -> Result<Option<Shot>, Failure>;
}

/// What one viewer does to the device; dropped, whatever it holds is let go.
pub trait Hands: Send {
    /// Does it.
    ///
    /// # Errors
    /// When the device does not take it.
    fn act(&mut self, input: Input) -> Result<(), Failure>;
    /// Whether a wheel's finger waits to be lifted by [`Hands::rest`].
    fn resting(&self) -> bool {
        false
    }
    /// The wheel stands still.
    ///
    /// # Errors
    /// As for [`Hands::act`].
    fn rest(&mut self) -> Result<(), Failure> {
        Ok(())
    }
}

/// A device whose screen can be shown live.
pub trait Device: Send + Sync {
    /// Its OS, as the contract spells it.
    fn os(&self) -> &'static str;
    /// Its pixels a point.
    fn scale(&self) -> f64;
    /// How round the corners of its glass are, in its pixels; 0 where it says nothing of them.
    fn corner(&self) -> u32 {
        0
    }
    /// Starts telling `changed` of every change of its screen, and says so once at first unless a
    /// picture is there already.
    ///
    /// # Errors
    /// When it cannot be watched.
    fn watch(&self, changed: Changed) -> Result<Box<dyn Watch>, Failure>;
    /// A new viewer's input.
    ///
    /// # Errors
    /// When the device takes none.
    fn hands(&self) -> Result<Box<dyn Hands>, Failure>;
}

/// Where a place of the upright picture is on the device's own panel.
pub(crate) fn on_panel(turn: Turn, (x, y): (f64, f64)) -> (f64, f64) {
    match turn {
        Turn::None => (x, y),
        Turn::Right => (y, 1.0 - x),
        Turn::Half => (1.0 - x, 1.0 - y),
        Turn::Left => (1.0 - y, x),
    }
}

/// Does a viewer's `inputs` to `device` as they come, until the viewer leaves; what the device
/// does not take is told to `refused`.
pub(crate) fn act(device: &dyn Device, inputs: &Receiver<Input>, refused: impl Fn(&Failure)) {
    let mut hands = match device.hands() {
        Ok(h) => h,
        Err(e) => return refused(&e),
    };
    let mut next = None;
    loop {
        let input = match next.take() {
            Some(i) => i,
            None if hands.resting() => match inputs.recv_timeout(RESTS) {
                Ok(i) => i,
                Err(RecvTimeoutError::Timeout) => {
                    if let Err(e) = hands.rest() {
                        refused(&e);
                    }
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            },
            None => match inputs.recv() {
                Ok(i) => i,
                Err(_) => return,
            },
        };
        // Where a pointer was is of no use once it is known to be further.
        next = inputs.try_recv().ok();
        if next.as_ref().is_some_and(|n| overtakes(n, &input)) {
            continue;
        }
        if let Err(e) = hands.act(input) {
            refused(&e);
        }
    }
}

/// Whether `next` makes `input` of no use: the same pointer, still moving.
fn overtakes(next: &Input, input: &Input) -> bool {
    let moving = |i: &Input| match i {
        Input::Pointer(p) if matches!(p.phase, Phase::Move | Phase::Hover) => Some((p.id, p.phase)),
        Input::Pointer(_)
        | Input::Scroll(_)
        | Input::Press(_)
        | Input::Text(_)
        | Input::Button(_) => None,
    };
    moving(input).is_some_and(|m| moving(next) == Some(m))
}

#[cfg(test)]
#[path = "view_device_tests.rs"]
mod tests;
