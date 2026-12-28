//! The edge of the OS: Apple's Virtualization framework behind a safe interface (describe a macOS
//! or Linux machine as a [`MachineSpec`], start or restore it as a [`Machine`], give it a VNC screen,
//! connect to its vsock ports, stop or suspend it), install macOS on it from Apple's restore image,
//! whether this Mac's screen is locked ([`screen_locked`]), [`vsock`] sockets for hosts and
//! guests, and what a guest's agent may do on its screen ([`access`]) and its display's modes
//! ([`display`]).
//! Elsewhere than macOS every framework call says it cannot.
#![allow(
    unsafe_code,
    reason = "the one crate that calls the OS directly (LS-SEC-3)"
)]

pub mod access;
pub mod display;
mod prompt;
mod session;
pub mod vsock;

pub use prompt::prompt;
pub use session::screen_locked;

mod spec;
pub use spec::{Display, MachineSpec, Platform, RestoreImage, Share};

mod record_spec;
pub use record_spec::{Codec, Film, Piece, RecordSpec, RecordStats, Sink, Still};

#[cfg(target_os = "macos")]
mod config;
#[cfg(target_os = "macos")]
mod config_linux;
#[cfg(target_os = "macos")]
mod delegate;
#[cfg(target_os = "macos")]
mod film;
#[cfg(target_os = "macos")]
pub use film::film;
#[cfg(target_os = "macos")]
mod frames;
#[cfg(target_os = "macos")]
pub use frames::{duration_ms, stills};
#[cfg(target_os = "macos")]
mod install;
#[cfg(target_os = "macos")]
mod live;
#[cfg(target_os = "macos")]
pub use live::{Encoded, LiveEncoder, OnEncoded};
#[cfg(target_os = "macos")]
mod machine;
#[cfg(target_os = "macos")]
mod machine_screen;
#[cfg(target_os = "macos")]
pub use machine_screen::Watched;
#[cfg(target_os = "macos")]
mod mainloop;
#[cfg(target_os = "macos")]
mod objc;
#[cfg(target_os = "macos")]
mod picture;
#[cfg(target_os = "macos")]
pub use picture::{Colours, Painter, Picture, Shared, Turn};
#[cfg(target_os = "macos")]
mod ready;
#[cfg(target_os = "macos")]
mod record;
#[cfg(target_os = "macos")]
mod record_host;
#[cfg(target_os = "macos")]
pub use record_host::FrameEncoder;
#[cfg(target_os = "macos")]
mod record_objc;
#[cfg(target_os = "macos")]
pub use record::{Recording, record};
#[cfg(target_os = "macos")]
mod sim;
#[cfg(target_os = "macos")]
pub use sim::{Simulator, Touch};
#[cfg(target_os = "macos")]
mod sim_hid;
#[cfg(target_os = "macos")]
mod sim_screen;
#[cfg(target_os = "macos")]
pub use sim_screen::Frame;
#[cfg(target_os = "macos")]
mod sim_turn;
#[cfg(target_os = "macos")]
pub use sim_turn::Held;
#[cfg(target_os = "macos")]
mod vnc;
#[cfg(target_os = "macos")]
pub use config::{new_machine_id, supported};
#[cfg(target_os = "macos")]
pub use install::{create_aux, latest, load};
#[cfg(target_os = "macos")]
pub use machine::{Event, Machine, State};
#[cfg(target_os = "macos")]
pub use mainloop::run_on_main;

#[cfg(not(target_os = "macos"))]
mod stub;
#[cfg(not(target_os = "macos"))]
pub use stub::{
    Event, FrameEncoder, Machine, Recording, State, create_aux, duration_ms, film, latest, load,
    new_machine_id, record, run_on_main, stills, supported,
};
#[cfg(not(target_os = "macos"))]
mod stub_live;
#[cfg(not(target_os = "macos"))]
pub use stub_live::{
    Colours, Encoded, Frame, Held, LiveEncoder, OnEncoded, Painter, Picture, Shared, Simulator,
    Touch, Turn, Watched,
};

/// A failure of the framework or the OS, in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VzError(pub String);

impl std::fmt::Display for VzError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for VzError {}

/// Why a restore image was not loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unloaded {
    /// The file is no restore image, or a spoiled one.
    Unreadable(VzError),
    /// Anything else: it is for another Mac, or reading it took too long.
    Other(VzError),
}

/// Why a machine's display cannot be watched through the framework.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unwatched {
    /// The machine was made with none.
    NoDisplay,
    /// This macOS shows it another way than the ones known here.
    Otherwise(VzError),
}

impl Unloaded {
    /// The failure in words.
    #[must_use]
    pub const fn why(&self) -> &VzError {
        match self {
            Self::Unreadable(e) | Self::Other(e) => e,
        }
    }
}

impl VzError {
    pub(crate) fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }
}
