//! The macOS strategy for styling (docs/CONTRACT.md §5): Homebrew, `defaults`, and AppleScript
//! scripts that are fixed text, never built from the profile. The resolution is set by the guest's
//! own agent (`twin guest display --set`, T44), its size given as an argument; services go back on
//! through the image's own `lean.sh` (T45).

use crate::code::{Code, Failure};
use crate::plan::{Action, OsStyle, Source, Step, image_extension};
use crate::profile::{Appearance, Dock, Resolution, Wallpaper};
use crate::record::Os;

/// Homebrew where it lives on Apple silicon.
const BREW: &str = "/opt/homebrew/bin/brew";
/// Where a wallpaper is put in.
const WALLPAPER_DIR: &str = "/Users/Shared/localix-twin";
/// The guest's agent, where the images put it (`images/macos/seed.sh`).
pub const GUEST_TWIN: &str = "/usr/local/bin/twin";
/// The lean step, kept in a ready image so its groups can be turned back on (T45).
pub const GUEST_LEAN: &str = "/usr/local/share/localix-twin/lean.sh";
const SET_DARK: &str =
    "tell application \"System Events\" to tell appearance preferences to set dark mode to true";
const SET_LIGHT: &str =
    "tell application \"System Events\" to tell appearance preferences to set dark mode to false";

/// macOS.
#[derive(Clone, Copy, Debug, Default)]
pub struct Macos;

fn defaults(id: &str, what: &str, args: &[&str]) -> Step {
    let mut argv = vec!["/usr/bin/defaults"];
    argv.extend_from_slice(args);
    Step::run(id, what, &argv)
}

fn restart(id: &str, app: &str) -> Step {
    Step::run(id, &format!("restart {app}"), &["/usr/bin/killall", app])
}

impl OsStyle for Macos {
    fn os(&self) -> Os {
        Os::Macos
    }

    fn packages(&self, names: &[String]) -> Result<Vec<Step>, Failure> {
        let mut argv = vec![BREW.to_owned(), "install".to_owned()];
        argv.extend(names.iter().cloned());
        Ok(vec![Step {
            id: "packages".into(),
            what: format!("install {} with Homebrew", names.join(", ")),
            action: Action::Argv(argv),
        }])
    }

    fn appearance(&self, a: Appearance) -> Result<Vec<Step>, Failure> {
        let (script, what) = match a {
            Appearance::Dark => (SET_DARK, "dark appearance"),
            Appearance::Light => (SET_LIGHT, "light appearance"),
        };
        Ok(vec![Step::run(
            "appearance",
            what,
            &["/usr/bin/osascript", "-e", script],
        )])
    }

    fn accent(&self, name: &str) -> Result<Vec<Step>, Failure> {
        let value = match name {
            "graphite" => "-1",
            "red" => "0",
            "orange" => "1",
            "yellow" => "2",
            "green" => "3",
            "blue" => "4",
            "purple" => "5",
            "pink" => "6",
            "multicolor" => {
                return Ok(vec![defaults(
                    "accent",
                    "multicolour accent",
                    &["delete", "-g", "AppleAccentColor"],
                )]);
            }
            other => {
                return Err(Failure::new(
                    Code::Usage,
                    format!(
                        "accent {other:?}: multicolor, blue, purple, pink, red, orange, yellow, green or graphite"
                    ),
                ));
            }
        };
        Ok(vec![defaults(
            "accent",
            &format!("{name} accent"),
            &["write", "-g", "AppleAccentColor", "-int", value],
        )])
    }

    fn wallpaper(&self, w: &Wallpaper) -> Result<Vec<Step>, Failure> {
        let (source, ext) = match w {
            Wallpaper::Color(c) => (Source::Color(c.clone()), "png".to_owned()),
            Wallpaper::Path(p) => (Source::Path(p.clone()), image_extension(p)),
        };
        let to = format!("{WALLPAPER_DIR}/wallpaper.{ext}");
        let script = format!(
            "tell application \"System Events\" to tell every desktop to set picture to \"{to}\""
        );
        Ok(vec![
            Step {
                id: "wallpaper-image".into(),
                what: "put the wallpaper image in".into(),
                action: Action::Put { source, to },
            },
            Step::run(
                "wallpaper-set",
                "set the wallpaper",
                &["/usr/bin/osascript", "-e", &script],
            ),
        ])
    }

    fn dock(&self, d: Dock) -> Result<Vec<Step>, Failure> {
        let mut steps = Vec::new();
        if let Some(hide) = d.autohide {
            steps.push(defaults(
                "dock-autohide",
                "dock autohide",
                &[
                    "write",
                    "com.apple.dock",
                    "autohide",
                    "-bool",
                    bool_text(hide),
                ],
            ));
        }
        if let Some(size) = d.size {
            steps.push(defaults(
                "dock-size",
                "dock icon size",
                &[
                    "write",
                    "com.apple.dock",
                    "tilesize",
                    "-int",
                    &size.to_string(),
                ],
            ));
        }
        if !steps.is_empty() {
            steps.push(restart("dock-restart", "Dock"));
        }
        Ok(steps)
    }

    fn desktop_icons(&self, show: bool) -> Result<Vec<Step>, Failure> {
        Ok(vec![
            defaults(
                "desktop-icons",
                "desktop icons",
                &[
                    "write",
                    "com.apple.finder",
                    "CreateDesktop",
                    "-bool",
                    bool_text(show),
                ],
            ),
            restart("desktop-restart", "Finder"),
        ])
    }

    fn resolution(&self, r: Resolution) -> Result<Vec<Step>, Failure> {
        let size = format!("{}x{}", r.width, r.height);
        Ok(vec![Step::run(
            "resolution",
            &format!("{size} display, HiDPI where it has one"),
            &[GUEST_TWIN, "guest", "display", "--set", &size],
        )])
    }

    fn services(&self, names: &[String]) -> Result<Vec<Step>, Failure> {
        let mut argv = vec![GUEST_LEAN.to_owned(), "on".to_owned()];
        argv.extend(names.iter().cloned());
        Ok(vec![Step {
            id: "services".into(),
            what: format!("turn {} back on", names.join(", ")),
            action: Action::Argv(argv),
        }])
    }

    /// macOS cannot take the clock out of the menu bar; `false` makes it the small analog face.
    fn menu_bar_clock(&self, show: bool) -> Result<Vec<Step>, Failure> {
        Ok(vec![
            defaults(
                "clock",
                "menu bar clock",
                &[
                    "write",
                    "com.apple.menuextra.clock",
                    "IsAnalog",
                    "-bool",
                    bool_text(!show),
                ],
            ),
            restart("clock-restart", "ControlCenter"),
        ])
    }
}

const fn bool_text(v: bool) -> &'static str {
    if v { "true" } else { "false" }
}
