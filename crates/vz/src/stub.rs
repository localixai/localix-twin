//! Elsewhere than macOS: the same interface, and every call says it cannot.

use crate::{MachineSpec, RestoreImage, VzError};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::mpsc::Sender;
use std::time::Duration;

fn no() -> VzError {
    VzError::new("Apple's Virtualization framework exists only on macOS")
}

/// What the framework said about a running machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// The guest shut itself down.
    GuestStopped,
    /// The machine stopped because of an error.
    Failed(String),
    /// The guest's agent announced itself.
    GuestReady,
}

/// What the machine is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Not running.
    Stopped,
}

/// Runs `work` here and now: without the framework there is no main queue to serve.
///
/// # Errors
/// Never.
pub fn run_on_main<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, VzError> {
    Ok(work())
}

/// No machine can exist here.
#[derive(Debug)]
pub struct Machine;

/// Whether this machine can run virtual machines: never here.
#[must_use]
pub const fn supported() -> bool {
    false
}

/// No identifiers here.
#[must_use]
pub const fn new_machine_id() -> Vec<u8> {
    Vec::new()
}

/// # Errors
/// Always.
pub fn latest() -> Result<RestoreImage, VzError> {
    Err(no())
}

/// # Errors
/// Always.
pub fn load(_: &Path) -> Result<RestoreImage, VzError> {
    Err(no())
}

/// # Errors
/// Always.
pub fn create_aux(_: &Path, _: &[u8]) -> Result<(), VzError> {
    Err(no())
}

impl Machine {
    /// # Errors
    /// Always.
    pub fn install(&self, _: &Path, _: impl FnMut(f64)) -> Result<(), VzError> {
        Err(no())
    }

    /// # Errors
    /// Always.
    pub fn new(_: &MachineSpec, _: Sender<Event>) -> Result<Self, VzError> {
        Err(no())
    }
    /// # Errors
    /// Always.
    pub fn start(&self, _: Option<&Path>) -> Result<(), VzError> {
        Err(no())
    }
    /// # Errors
    /// Always.
    pub fn serve_screen(&self, _: u16, _: &str) -> Result<(), VzError> {
        Err(no())
    }
    /// Stopped.
    #[must_use]
    pub const fn state(&self) -> State {
        State::Stopped
    }
    /// # Errors
    /// Always.
    pub fn request_stop(&self) -> Result<(), VzError> {
        Err(no())
    }
    /// # Errors
    /// Always.
    pub fn stop(&self) -> Result<(), VzError> {
        Err(no())
    }
    /// # Errors
    /// Always.
    pub fn suspend(&self, _: &Path) -> Result<(), VzError> {
        Err(no())
    }
    /// # Errors
    /// Always.
    pub fn connect(&self, _: u32, _: Duration) -> Result<UnixStream, VzError> {
        Err(no())
    }
    /// # Errors
    /// Always.
    pub fn listen_ready(&self, _: u32, _: Sender<Event>) -> Result<(), VzError> {
        Err(no())
    }
}

/// A recording; there is none elsewhere than macOS.
pub struct Recording;

impl Recording {
    /// Never reached: no recording starts here.
    ///
    /// # Errors
    /// Always.
    pub fn stop(self) -> Result<crate::RecordStats, VzError> {
        Err(VzError::new("recording the screen needs macOS"))
    }
}

/// Recording the screen needs macOS.
///
/// # Errors
/// Always.
pub fn record(_: crate::RecordSpec, _: crate::Sink) -> Result<Recording, VzError> {
    Err(VzError::new("recording the screen needs macOS"))
}

/// An encoder of frames; there is none elsewhere than macOS.
pub struct FrameEncoder;

impl FrameEncoder {
    /// Recording needs macOS.
    ///
    /// # Errors
    /// Always.
    pub fn new(_: crate::Codec, _: u32, _: u32, _: u32, _: crate::Sink) -> Result<Self, VzError> {
        Err(VzError::new("recording the screen needs macOS"))
    }

    /// Never reached.
    #[must_use]
    pub const fn size(&self) -> (u32, u32) {
        (0, 0)
    }

    /// Never reached.
    ///
    /// # Errors
    /// Always.
    pub fn push(&mut self, _: &[u8], _: u32, _: u32, _: usize, _: u64) -> Result<bool, VzError> {
        Err(VzError::new("recording the screen needs macOS"))
    }

    /// Never reached.
    ///
    /// # Errors
    /// Always.
    pub fn finish(self) -> Result<crate::RecordStats, VzError> {
        Err(VzError::new("recording the screen needs macOS"))
    }
}

/// Filming through a camera needs macOS.
///
/// # Errors
/// Always.
pub fn film(_: &crate::Film) -> Result<u64, VzError> {
    Err(VzError::new("filming a recording needs macOS"))
}

/// A recording's length; macOS only.
///
/// # Errors
/// Always, elsewhere than macOS.
pub fn duration_ms(_: &Path) -> Result<u64, VzError> {
    Err(VzError::new("reading a recording needs macOS"))
}

/// Frames of a recording; macOS only.
///
/// # Errors
/// Always, elsewhere than macOS.
pub fn stills(_: &Path, _: &[f64], _: f64) -> Result<Vec<Option<crate::Still>>, VzError> {
    Err(VzError::new("reading a recording's frames needs macOS"))
}

/// A frame's size; see the macOS module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
    /// Bytes from one row to the next.
    pub stride: usize,
}

/// A finger's phase; see the macOS module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    /// It touches.
    Down,
    /// It moves.
    Move,
    /// It lifts.
    Up,
}

/// An iOS Simulator device; there is none elsewhere than macOS.
pub struct Simulator;

impl Simulator {
    /// The iOS Simulator needs macOS.
    ///
    /// # Errors
    /// Always.
    pub fn open(_: &Path, _: &Path, _: &str) -> Result<Self, VzError> {
        Err(VzError::new("the iOS Simulator needs macOS"))
    }

    /// Never reached.
    ///
    /// # Errors
    /// Always.
    pub fn frame(&self, _: &mut Vec<u8>) -> Result<Frame, VzError> {
        Err(VzError::new("the iOS Simulator needs macOS"))
    }

    /// Never reached.
    pub fn on_change(&self, _: impl Fn() + Send + Sync + 'static) {}

    /// Never reached.
    ///
    /// # Errors
    /// Always.
    pub fn touch(&self, _: f64, _: f64, _: Touch) -> Result<(), VzError> {
        Err(VzError::new("the iOS Simulator needs macOS"))
    }

    /// Never reached.
    ///
    /// # Errors
    /// Always.
    pub fn key(&self, _: u32, _: bool) -> Result<(), VzError> {
        Err(VzError::new("the iOS Simulator needs macOS"))
    }

    /// Never reached.
    ///
    /// # Errors
    /// Always.
    pub fn button(&self, _: u32, _: bool) -> Result<(), VzError> {
        Err(VzError::new("the iOS Simulator needs macOS"))
    }
}
