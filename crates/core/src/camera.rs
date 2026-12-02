//! The live camera of a recording (T51): what was done while it ran (`Act`), how the camera films
//! (`Lens`: how close, which shape) and what it films at each frame (`Crop`). Where it goes is
//! `camera_path`. Pure: the frames are drawn at the edge.

use crate::code::Failure;
use serde_json::Value;

/// Something done during a recording, at `t` ms from its first frame, in screen pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// The pointer was here.
    Point {
        /// When, ms from the first frame.
        t: f64,
        /// Screen x.
        x: f64,
        /// Screen y.
        y: f64,
    },
    /// A button went down here.
    Press {
        /// When, ms from the first frame.
        t: f64,
        /// Screen x.
        x: f64,
        /// Screen y.
        y: f64,
    },
    /// Keys were typed from `t` to `until`.
    Type {
        /// When typing began, ms from the first frame.
        t: f64,
        /// When it ended.
        until: f64,
        /// Where the typed text appeared on the screen, when the video shows it (`typed_area`);
        /// for a key (typing shorter than `KEY_MS`), what the key changed.
        area: Option<Area>,
    },
}

/// A box on the screen, in screen pixels from its top left: left, top, right, bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    /// Left edge.
    pub x0: f64,
    /// Top edge.
    pub y0: f64,
    /// Right edge.
    pub x1: f64,
    /// Bottom edge.
    pub y1: f64,
}

impl Area {
    /// The same box with every coordinate multiplied by `kx` across and `ky` down.
    #[must_use]
    pub fn scaled(self, kx: f64, ky: f64) -> Self {
        Self {
            x0: self.x0 * kx,
            y0: self.y0 * ky,
            x1: self.x1 * kx,
            y1: self.y1 * ky,
        }
    }
}

impl Act {
    pub(crate) fn at(&self) -> f64 {
        match *self {
            Self::Point { t, .. } | Self::Press { t, .. } | Self::Type { t, .. } => t,
        }
    }
}

/// Typing shorter than this is a key (Return, a shortcut) or a paste: what it changes is a result
/// to show whole, not a line of text to follow.
pub const KEY_MS: f64 = 100.0;

/// The shape of the film.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aspect {
    /// The screen's own.
    Source,
    /// 16:9.
    Wide,
    /// 9:16, for a phone.
    Tall,
    /// 1:1.
    Square,
}

impl Aspect {
    /// Reads `source`, `16:9`, `9:16` or `1:1`.
    ///
    /// # Errors
    /// `usage` for anything else.
    pub fn parse(s: &str) -> Result<Self, Failure> {
        match s {
            "source" => Ok(Self::Source),
            "16:9" => Ok(Self::Wide),
            "9:16" => Ok(Self::Tall),
            "1:1" => Ok(Self::Square),
            other => Err(Failure::usage(format!(
                "aspect is source, 16:9, 9:16 or 1:1, not {other:?}"
            ))),
        }
    }

    /// Its name as `parse` reads it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Source => "source",
            Self::Wide => "16:9",
            Self::Tall => "9:16",
            Self::Square => "1:1",
        }
    }

    /// Width over height, or none for the screen's own.
    pub(crate) const fn ratio(self) -> Option<f64> {
        match self {
            Self::Source => None,
            Self::Wide => Some(16.0 / 9.0),
            Self::Tall => Some(9.0 / 16.0),
            Self::Square => Some(1.0),
        }
    }
}

/// How the camera films.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    /// How close it comes in, 1 (never) to 4.
    pub zoom: f64,
    /// The film's shape.
    pub aspect: Aspect,
}

impl Lens {
    /// Checks a lens; what is missing takes its default (1.8, the screen's shape).
    ///
    /// # Errors
    /// `usage` for a zoom outside 1 to 4 or an unknown aspect.
    pub fn new(zoom: Option<f64>, aspect: Option<&str>) -> Result<Self, Failure> {
        let zoom = zoom.unwrap_or(1.8);
        if !(1.0..=4.0).contains(&zoom) {
            return Err(Failure::usage("zoom is 1 to 4"));
        }
        let aspect = aspect.map_or(Ok(Aspect::Source), Aspect::parse)?;
        Ok(Self { zoom, aspect })
    }

    /// A lens from a named preset, its zoom or shape overridden where given: `short` (9:16, in
    /// to 2.2, for Shorts, Reels and a phone), `demo` (16:9, 1.8), `square` (1:1, 2.0) and
    /// `screen` (the screen's shape, 1.8); with no preset, as `new`.
    ///
    /// # Errors
    /// `usage` for an unknown preset, or as `new`.
    pub fn pick(
        preset: Option<&str>,
        zoom: Option<f64>,
        aspect: Option<&str>,
    ) -> Result<Self, Failure> {
        let (z, a) = match preset {
            None => return Self::new(zoom, aspect),
            Some("short") => (2.2, "9:16"),
            Some("demo") => (1.8, "16:9"),
            Some("square") => (2.0, "1:1"),
            Some("screen") => (1.8, "source"),
            Some(other) => {
                return Err(Failure::usage(format!(
                    "preset is short, demo, square or screen, not {other:?}"
                )));
            }
        };
        Self::new(Some(zoom.unwrap_or(z)), Some(aspect.unwrap_or(a)))
    }

    /// As JSON, the way `from_json` reads it back.
    #[must_use]
    pub fn to_json(self) -> Value {
        serde_json::json!({ "zoom": self.zoom, "aspect": self.aspect.name() })
    }

    /// Reads a lens written by `to_json`.
    ///
    /// # Errors
    /// As `new`.
    pub fn from_json(v: &Value) -> Result<Self, Failure> {
        Self::new(
            v.get("zoom").and_then(Value::as_f64),
            v.get("aspect").and_then(Value::as_str),
        )
    }

    /// The film's size in pixels for a video of `w`×`h`: the screen's shape at most 1920 wide,
    /// else 1920×1080, 1080×1920 or 1080×1080; even, as encoders want.
    #[must_use]
    pub fn out_size(self, w: u32, h: u32) -> (u32, u32) {
        let even = |v: f64| {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a size from 2 to 1920, rounded"
            )]
            let n = (v / 2.0).round().max(1.0) as u32;
            n * 2
        };
        match self.aspect {
            Aspect::Source => {
                let k = (1920.0 / f64::from(w.max(1))).min(1.0);
                (even(f64::from(w) * k), even(f64::from(h) * k))
            }
            Aspect::Wide => (1920, 1080),
            Aspect::Tall => (1080, 1920),
            Aspect::Square => (1080, 1080),
        }
    }
}

/// A crop of a frame, in the video's pixels from its top left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop {
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Width.
    pub w: f64,
    /// Height.
    pub h: f64,
}

#[cfg(test)]
#[path = "camera_tests.rs"]
mod tests;
