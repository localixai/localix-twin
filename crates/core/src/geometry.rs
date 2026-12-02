//! What a screenshot covers and how its pixels map back to the screen (docs/CONTRACT.md T9, T10):
//! a region in screen pixels, cut first, then a scale, from `--scale` or from `--max` (the longer
//! side at most that many pixels, never enlarged). The last full shot is the one space clicks and
//! regions are read in, so a point picked in it means the same place to every command.

use crate::code::Failure;
use serde::{Deserialize, Serialize};

/// The longer side of a screenshot by default (T9).
pub const DEFAULT_MAX: u32 = 1568;

/// A rectangle in screen pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Region {
    /// Left edge.
    pub x: u32,
    /// Top edge.
    pub y: u32,
    /// Width.
    pub w: u32,
    /// Height.
    pub h: u32,
}

impl Region {
    /// Reads `x,y,w,h`.
    ///
    /// # Errors
    /// `usage` for anything else or an empty rectangle.
    pub fn parse(text: &str) -> Result<Self, Failure> {
        let bad = || Failure::usage(format!("bad region {text:?}: expected x,y,w,h"));
        let parts: Vec<u32> = text
            .split(',')
            .map(|p| {
                p.trim()
                    .parse::<u32>()
                    .map_err(|e| Failure::usage(format!("{}: {e}", bad().message)))
            })
            .collect::<Result<_, _>>()?;
        match parts.as_slice() {
            [x, y, w, h] if *w > 0 && *h > 0 => Ok(Self {
                x: *x,
                y: *y,
                w: *w,
                h: *h,
            }),
            _ => Err(bad()),
        }
    }
}

/// How a screenshot is asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotSpec {
    /// The part of the screen, or all of it.
    pub region: Option<Region>,
    /// A fixed scale; wins over `max`.
    pub scale: Option<f64>,
    /// The longer side at most.
    pub max: u32,
}

impl Default for ShotSpec {
    fn default() -> Self {
        Self {
            region: None,
            scale: None,
            max: DEFAULT_MAX,
        }
    }
}

/// A screenshot's geometry: what it covers and its size. Kept after a shot, so later clicks in
/// its pixels reach the right screen pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shot {
    /// The screen's width.
    pub screen_width: u32,
    /// The screen's height.
    pub screen_height: u32,
    /// What the shot covers.
    pub region: Region,
    /// Shot pixels per screen pixel.
    pub scale: f64,
    /// The shot's width.
    pub width: u32,
    /// The shot's height.
    pub height: u32,
}

impl Shot {
    /// The shot `spec` asks for of a `width` x `height` screen.
    ///
    /// # Errors
    /// `usage` for a region outside the screen or a scale outside (0, 1].
    pub fn plan(width: u32, height: u32, spec: &ShotSpec) -> Result<Self, Failure> {
        let region = spec.region.unwrap_or(Region {
            x: 0,
            y: 0,
            w: width,
            h: height,
        });
        let inside = region.x.checked_add(region.w).is_some_and(|r| r <= width)
            && region.y.checked_add(region.h).is_some_and(|b| b <= height);
        if !inside {
            return Err(Failure::usage(format!(
                "region {},{},{},{} is outside the {width}x{height} screen",
                region.x, region.y, region.w, region.h
            )));
        }
        let scale = match spec.scale {
            Some(s) if s > 0.0 && s <= 1.0 => s,
            Some(s) => return Err(Failure::usage(format!("scale {s} is outside (0, 1]"))),
            None if spec.max == 0 => return Err(Failure::usage("max must be at least 1")),
            None => (f64::from(spec.max) / f64::from(region.w.max(region.h))).min(1.0),
        };
        Ok(Self {
            screen_width: width,
            screen_height: height,
            region,
            scale,
            width: scaled(region.w, scale),
            height: scaled(region.h, scale),
        })
    }

    /// The identity: shot pixels are screen pixels.
    #[must_use]
    pub const fn identity(width: u32, height: u32) -> Self {
        Self {
            screen_width: width,
            screen_height: height,
            region: Region {
                x: 0,
                y: 0,
                w: width,
                h: height,
            },
            scale: 1.0,
            width,
            height,
        }
    }

    /// The screen pixels a region given in this shot's pixels covers; not clipped, so a region
    /// past the edge stays past it and the plan refuses it.
    #[must_use]
    pub fn region_to_screen(&self, r: Region) -> Region {
        let at = |base: u32, v: u32| to_u32(f64::from(base) + (f64::from(v) / self.scale).round());
        let (x, y) = (at(self.region.x, r.x), at(self.region.y, r.y));
        let right = at(self.region.x, r.x.saturating_add(r.w));
        let bottom = at(self.region.y, r.y.saturating_add(r.h));
        Region {
            x,
            y,
            w: right.saturating_sub(x).max(1),
            h: bottom.saturating_sub(y).max(1),
        }
    }

    /// Whether this shot was taken of a screen of `width` x `height`: one of another size (the
    /// resolution changed since) maps to the wrong places.
    #[must_use]
    pub const fn fits(&self, width: u32, height: u32) -> bool {
        self.screen_width == width && self.screen_height == height
    }

    /// The screen pixel under shot pixel `(x, y)`, kept on the screen.
    #[must_use]
    pub fn to_screen(&self, x: f64, y: f64) -> (u16, u16) {
        let sx = f64::from(self.region.x) + (x / self.scale).round();
        let sy = f64::from(self.region.y) + (y / self.scale).round();
        (
            clamp_u16(sx, self.screen_width),
            clamp_u16(sy, self.screen_height),
        )
    }
}

/// `n * scale`, rounded, at least 1.
#[must_use]
pub fn scaled(n: u32, scale: f64) -> u32 {
    to_u32((f64::from(n) * scale).round()).max(1)
}

/// A float, already rounded, as a `u32` kept inside `0..=u32::MAX`.
#[must_use]
pub fn to_u32(v: f64) -> u32 {
    let clamped = v.clamp(0.0, f64::from(u32::MAX));
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0..=u32::MAX on the line above"
    )]
    let out = clamped as u32;
    out
}

/// A screen coordinate kept inside `0..size` (and a `u16`, as RFB carries it).
fn clamp_u16(v: f64, size: u32) -> u16 {
    let top = f64::from(size.saturating_sub(1).min(u32::from(u16::MAX)));
    u16::try_from(to_u32(v.clamp(0.0, top))).unwrap_or(u16::MAX)
}

#[cfg(test)]
#[path = "geometry_tests.rs"]
mod tests;
