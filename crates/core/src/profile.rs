//! A style profile (docs/CONTRACT.md §5, T27): how a twin should look and what it should hold,
//! read strictly. Every field is optional; an unknown one is `usage`, naming it.

use crate::code::Failure;
use serde::Deserialize;

/// Dark or light.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    /// Dark mode.
    Dark,
    /// Light mode.
    Light,
}

/// The wallpaper: a solid colour `twin` renders, or a host image copied in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wallpaper {
    /// `#rrggbb`.
    Color(String),
    /// A path on the host.
    Path(String),
}

/// The dock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dock {
    /// Hide it until the pointer reaches it.
    pub autohide: Option<bool>,
    /// Icon size in points, 16 to 128.
    pub size: Option<u32>,
}

/// A screen resolution.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resolution {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

/// A host file copied into the twin.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileCopy {
    /// The host path.
    pub from: String,
    /// The guest path.
    pub to: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireWallpaper {
    color: Option<String>,
    path: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Wire {
    appearance: Option<String>,
    accent: Option<String>,
    wallpaper: Option<WireWallpaper>,
    dock: Option<Dock>,
    desktop_icons: Option<bool>,
    menu_bar_clock: Option<bool>,
    resolution: Option<Resolution>,
    packages: Option<Vec<String>>,
    files: Option<Vec<FileCopy>>,
    run: Option<Vec<Vec<String>>>,
    services: Option<Vec<String>>,
}

/// The services the ready image turned off, by the names a profile turns them back on with
/// (T45); `images/macos/lean.sh` knows the same groups.
pub const SERVICES: [&str; 9] = [
    "siri",
    "spotlight",
    "widgets",
    "home",
    "calls",
    "photos",
    "suggestions",
    "intelligence",
    "timeMachine",
];

/// A valid profile.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profile {
    /// Dark or light.
    pub appearance: Option<Appearance>,
    /// An accent colour's name.
    pub accent: Option<String>,
    /// The wallpaper.
    pub wallpaper: Option<Wallpaper>,
    /// The dock.
    pub dock: Option<Dock>,
    /// Icons on the desktop.
    pub desktop_icons: Option<bool>,
    /// The clock in the menu bar.
    pub menu_bar_clock: Option<bool>,
    /// The screen's resolution.
    pub resolution: Option<Resolution>,
    /// Packages to install.
    pub packages: Vec<String>,
    /// Files to copy in.
    pub files: Vec<FileCopy>,
    /// Services the ready image turned off, turned back on (T45), each one of `SERVICES`.
    pub services: Vec<String>,
    /// Programs to run last, each an argv.
    pub run: Vec<Vec<String>>,
}

impl Profile {
    /// Reads a profile's JSON text.
    ///
    /// # Errors
    /// `usage` naming the field that is unknown or wrong.
    pub fn from_json(text: &str) -> Result<Self, Failure> {
        let w: Wire = serde_json::from_str(text)
            .map_err(|e| Failure::usage(format!("style profile: {e}")))?;
        let appearance = match w.appearance.as_deref() {
            None => None,
            Some("dark") => Some(Appearance::Dark),
            Some("light") => Some(Appearance::Light),
            Some(other) => {
                return Err(Failure::usage(format!(
                    "appearance {other:?}: dark or light"
                )));
            }
        };
        let wallpaper = match w.wallpaper {
            None => None,
            Some(WireWallpaper {
                color: Some(c),
                path: None,
            }) => Some(Wallpaper::Color(colour(&c)?)),
            Some(WireWallpaper {
                color: None,
                path: Some(p),
            }) if !p.is_empty() => Some(Wallpaper::Path(p)),
            Some(_) => return Err(Failure::usage("wallpaper: exactly one of color or path")),
        };
        if let Some(size) = w
            .dock
            .and_then(|d| d.size)
            .filter(|s| !(16..=128).contains(s))
        {
            return Err(Failure::usage(format!("dock.size {size}: 16 to 128")));
        }
        if let Some(r) = w.resolution.filter(|r| r.width == 0 || r.height == 0) {
            return Err(Failure::usage(format!(
                "resolution {}x{} is empty",
                r.width, r.height
            )));
        }
        let packages = w.packages.unwrap_or_default();
        if let Some(bad) = packages
            .iter()
            .find(|p| p.is_empty() || p.starts_with('-') || p.contains(char::is_whitespace))
        {
            return Err(Failure::usage(format!(
                "packages: {bad:?} is not a package name"
            )));
        }
        let services = w.services.unwrap_or_default();
        if let Some(bad) = services.iter().find(|s| !SERVICES.contains(&s.as_str())) {
            return Err(Failure::usage(format!(
                "services: {bad:?} is not one of {}",
                SERVICES.join(", ")
            )));
        }
        let run = w.run.unwrap_or_default();
        if run.iter().any(Vec::is_empty) {
            return Err(Failure::usage("run: every entry is a non-empty argv"));
        }
        Ok(Self {
            appearance,
            accent: w.accent,
            wallpaper,
            dock: w.dock,
            desktop_icons: w.desktop_icons,
            menu_bar_clock: w.menu_bar_clock,
            resolution: w.resolution,
            packages,
            files: w.files.unwrap_or_default(),
            services,
            run,
        })
    }
}

/// `#rrggbb`, lowercased.
fn colour(text: &str) -> Result<String, Failure> {
    let hex = text
        .strip_prefix('#')
        .filter(|h| h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit()));
    hex.map(|h| format!("#{}", h.to_ascii_lowercase()))
        .ok_or_else(|| Failure::usage(format!("wallpaper.color {text:?}: #rrggbb")))
}

/// The red, green and blue of a `#rrggbb` colour.
#[must_use]
pub fn rgb(colour: &str) -> [u8; 3] {
    let byte = |at: usize| {
        colour
            .get(at..at + 2)
            .and_then(|h| u8::from_str_radix(h, 16).ok())
            .unwrap_or(0)
    };
    [byte(1), byte(3), byte(5)]
}

#[cfg(test)]
#[path = "profile_tests.rs"]
mod tests;
