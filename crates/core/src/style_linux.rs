//! The Linux strategy for styling (docs/CONTRACT.md §5): apt for packages, and GNOME's settings
//! for the appearance and the wallpaper. The rest is not supported: desktops differ too much.

use crate::code::Failure;
use crate::plan::{Action, OsStyle, Source, Step, image_extension};
use crate::profile::{Appearance, Wallpaper};
use crate::record::Os;

/// Where a wallpaper is put in.
const WALLPAPER_DIR: &str = "/var/tmp/localix-twin";

/// Linux.
#[derive(Clone, Copy, Debug, Default)]
pub struct Linux;

impl OsStyle for Linux {
    fn os(&self) -> Os {
        Os::Linux
    }

    fn packages(&self, names: &[String]) -> Result<Vec<Step>, Failure> {
        let mut argv = vec!["apt-get".to_owned(), "install".to_owned(), "-y".to_owned()];
        argv.extend(names.iter().cloned());
        Ok(vec![
            Step::run(
                "packages-update",
                "update the package lists",
                &["apt-get", "update"],
            ),
            Step {
                id: "packages".into(),
                what: format!("install {} with apt", names.join(", ")),
                action: Action::Argv(argv),
            },
        ])
    }

    fn appearance(&self, a: Appearance) -> Result<Vec<Step>, Failure> {
        let scheme = match a {
            Appearance::Dark => "prefer-dark",
            Appearance::Light => "prefer-light",
        };
        Ok(vec![Step::run(
            "appearance",
            "colour scheme",
            &[
                "gsettings",
                "set",
                "org.gnome.desktop.interface",
                "color-scheme",
                scheme,
            ],
        )])
    }

    fn wallpaper(&self, w: &Wallpaper) -> Result<Vec<Step>, Failure> {
        let (source, ext) = match w {
            Wallpaper::Color(c) => (Source::Color(c.clone()), "png".to_owned()),
            Wallpaper::Path(p) => (Source::Path(p.clone()), image_extension(p)),
        };
        let to = format!("{WALLPAPER_DIR}/wallpaper.{ext}");
        let uri = format!("file://{to}");
        Ok(vec![
            Step {
                id: "wallpaper-image".into(),
                what: "put the wallpaper image in".into(),
                action: Action::Put { source, to },
            },
            Step::run(
                "wallpaper-set",
                "set the wallpaper",
                &[
                    "gsettings",
                    "set",
                    "org.gnome.desktop.background",
                    "picture-uri",
                    &uri,
                ],
            ),
            Step::run(
                "wallpaper-set-dark",
                "set the dark wallpaper",
                &[
                    "gsettings",
                    "set",
                    "org.gnome.desktop.background",
                    "picture-uri-dark",
                    &uri,
                ],
            ),
        ])
    }
}
