//! Turning an iOS Simulator device (docs/CONTRACT.md T68): iOS hears which way it is held from the
//! event a real one's sensors make, a Mach message to the port its interface server listens on.

use crate::VzError;
use crate::objc::{describe, string};
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::NSError;

/// The port of the interface server, by its name in the device.
const PORT: &str = "PurpleWorkspacePort";

/// A message's length in 32-bit words, its header included.
const WORDS: usize = 27;
/// `MACH_MSG_TYPE_COPY_SEND` for the remote port.
const COPY_SEND: u32 = 0x13;
/// The kind of message the interface server reads events from.
const EVENT: u32 = 0x7b;
/// "The device is held another way", sent by the host.
const TURNED: u32 = 50 | 0x2_0000;

/// Which way a device is held, as iOS numbers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// Upright.
    Upright,
    /// On its side, its top to the left.
    Side,
}

unsafe extern "C" {
    fn mach_msg_send(message: *mut u32) -> i32;
}

/// The message saying the device is held as `held`, to `port`.
fn message(port: u32, held: Held) -> [u32; WORDS] {
    let mut m = [0; WORDS];
    let size = u32::try_from(WORDS * 4).unwrap_or(u32::MAX);
    let way = match held {
        Held::Upright => 1,
        Held::Side => 3,
    };
    // The header, then the event: its kind, and after its unused places the four bytes it carries.
    for (at, word) in [
        (0, COPY_SEND),
        (1, size),
        (2, port),
        (5, EVENT),
        (6, TURNED),
        (18, 4),
        (19, way),
    ] {
        if let Some(to) = m.get_mut(at) {
            *to = word;
        }
    }
    m
}

/// Tells `device` it is held as `held`.
///
/// # Errors
/// When its interface server is not there or does not take it.
pub(crate) fn hold(device: &AnyObject, held: Held) -> Result<(), VzError> {
    let name = string(PORT);
    let mut why: *mut NSError = std::ptr::null_mut();
    // SAFETY: CoreSimulator's lookup of a port by name: an NSString in, an error out, a port or 0
    // back.
    let port: u32 = unsafe { msg_send![device, lookup: &*name, error: &mut why] };
    if port == 0 {
        // SAFETY: an error the callee autoreleased, or null.
        let why = unsafe { Retained::retain(why) }.map_or_else(String::new, |e| describe(&e));
        return Err(VzError::new(format!("the device cannot be turned: {why}")));
    }
    let mut m = message(port, held);
    // SAFETY: a whole message with its true size in its header; the port is a send right of ours.
    let status = unsafe { mach_msg_send(m.as_mut_ptr()) };
    if status == 0 {
        Ok(())
    } else {
        Err(VzError::new(format!(
            "the device was not turned ({status})"
        )))
    }
}

#[cfg(test)]
#[path = "sim_turn_tests.rs"]
mod tests;
