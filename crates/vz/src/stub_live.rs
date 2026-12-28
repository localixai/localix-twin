//! Elsewhere than macOS: the iOS Simulator and the live screen's encoder (T61, T68), of which there
//! is none, behind the same interface.

use crate::VzError;
use std::path::Path;
use std::sync::Arc;

fn no() -> VzError {
    VzError::new("this needs macOS")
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

/// Which way a device is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// Upright.
    Upright,
    /// On its side.
    Side,
}

/// How far a device is turned.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Turn {
    /// Upright as it is.
    #[default]
    None,
    /// A quarter clockwise.
    Right,
    /// Half a turn.
    Half,
    /// A quarter counter-clockwise.
    Left,
}

/// The colours a picture's numbers stand for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Colours {
    /// sRGB's own.
    #[default]
    Standard,
    /// Display P3's.
    Wide,
}

/// One picture; none is ever made here.
#[derive(Clone, Debug)]
pub struct Picture {
    /// What its numbers stand for.
    pub colours: Colours,
    /// What turns it upright.
    pub turn: Turn,
}

impl Picture {
    /// Never reached.
    #[must_use]
    pub const fn size(&self) -> (u32, u32) {
        (0, 0)
    }
}

/// Makes pictures of a frame held in memory; none is made here.
#[derive(Debug, Default)]
pub struct Painter(());

impl Painter {
    /// # Errors
    /// Always.
    pub fn picture(&mut self, _: (u32, u32), _: &[u8]) -> Result<Picture, VzError> {
        Err(no())
    }
}

/// Memory shared with another process; none is made here.
#[derive(Debug)]
pub struct Shared;

impl Shared {
    /// # Errors
    /// Always.
    pub fn new(_: &Path, _: usize) -> Result<Self, VzError> {
        Err(no())
    }

    /// # Errors
    /// Always.
    pub fn picture(&mut self, _: u32, _: u32) -> Result<Picture, VzError> {
        Err(no())
    }
}

/// What the encoder made of one picture.
pub enum Encoded<'a> {
    /// Its H.264.
    Picture {
        /// Its number.
        number: u32,
        /// When it was made.
        made: f64,
        /// The stream's `avcC` record, on a picture that decodes by itself.
        description: Option<Vec<u8>>,
        /// Its bytes.
        bytes: &'a [u8],
    },
    /// It was let go.
    Dropped {
        /// Its number.
        number: u32,
    },
}

/// Where what is encoded goes.
pub type OnEncoded = Arc<dyn Fn(Encoded<'_>) + Send + Sync>;

/// The live encoder; none starts here.
#[derive(Debug)]
pub struct LiveEncoder;

impl LiveEncoder {
    /// # Errors
    /// Always.
    pub fn new(_: (u32, u32), _: Colours, _: OnEncoded) -> Result<Self, VzError> {
        Err(no())
    }

    /// Never reached.
    #[must_use]
    pub const fn makes(&self, _: (u32, u32), _: Colours) -> bool {
        false
    }

    /// # Errors
    /// Always.
    pub fn encode(&mut self, _: &Picture, _: u32, _: f64, _: bool) -> Result<(), VzError> {
        Err(no())
    }
}

/// An iOS Simulator device; there is none elsewhere than macOS.
pub struct Simulator;

impl Simulator {
    /// The iOS Simulator needs macOS.
    ///
    /// # Errors
    /// Always.
    pub fn open(_: &Path, _: &Path, _: &str) -> Result<Self, VzError> {
        Err(no())
    }

    /// Never reached.
    ///
    /// # Errors
    /// Always.
    pub fn frame(&self, _: &mut Vec<u8>) -> Result<Frame, VzError> {
        Err(no())
    }

    /// Never reached.
    pub fn watch(&self, _: impl Fn() + Send + Sync + 'static) -> u64 {
        0
    }

    /// Never reached.
    pub const fn unwatch(&self, _: u64) {}

    /// Never reached.
    ///
    /// # Errors
    /// Always.
    pub fn picture(&self) -> Result<Picture, VzError> {
        Err(no())
    }

    /// Never reached.
    #[must_use]
    pub const fn turn(&self) -> Turn {
        Turn::None
    }

    /// Never reached.
    #[must_use]
    pub const fn scale(&self) -> f64 {
        1.0
    }

    /// Never reached.
    ///
    /// # Errors
    /// Always.
    pub fn pinch(&self, _: (f64, f64), _: (f64, f64), _: Touch) -> Result<(), VzError> {
        Err(no())
    }

    /// Never reached.
    ///
    /// # Errors
    /// Always.
    pub fn volume(&self, _: bool, _: bool) -> Result<(), VzError> {
        Err(no())
    }

    /// Never reached.
    ///
    /// # Errors
    /// Always.
    pub fn hold(&self, _: Held) -> Result<(), VzError> {
        Err(no())
    }

    /// Never reached.
    ///
    /// # Errors
    /// Always.
    pub fn touch(&self, _: f64, _: f64, _: Touch) -> Result<(), VzError> {
        Err(no())
    }

    /// Never reached.
    ///
    /// # Errors
    /// Always.
    pub fn key(&self, _: u32, _: bool) -> Result<(), VzError> {
        Err(no())
    }

    /// Never reached.
    ///
    /// # Errors
    /// Always.
    pub fn button(&self, _: u32, _: bool) -> Result<(), VzError> {
        Err(no())
    }
}

/// A machine's display being watched; none is here.
#[derive(Debug)]
pub struct Watched;

impl Watched {
    /// # Errors
    /// Always.
    pub fn picture(&self) -> Result<Option<Picture>, VzError> {
        Err(no())
    }
}

impl crate::Machine {
    /// # Errors
    /// Always.
    pub fn watch(
        self: &Arc<Self>,
        _: impl Fn() + Send + Sync + 'static,
    ) -> Result<Watched, crate::Unwatched> {
        Err(crate::Unwatched::Otherwise(no()))
    }
}
