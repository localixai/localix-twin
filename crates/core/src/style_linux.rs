//! The Linux strategy for styling (docs/CONTRACT.md §5), for the Linux image's Xfce desktop
//! (T54): apt through `sudo -n` for packages, Xfce's settings (`xfconf-query`, as the logged-in
//! user, whose display and bus the agent has) for the appearance, the wallpaper and the desktop's
//! icons, and `xrandr` for the resolution, read in pixels as the screen is at 1x. The dock, the
//! accent, the menu bar's clock and the services are macOS's and not supported.

use crate::code::Failure;
use crate::plan::{Action, OsStyle, Source, Step, image_extension};
use crate::profile::{Appearance, Resolution, Wallpaper};
use crate::record::Os;

/// Where a wallpaper is put in.
const WALLPAPER_DIR: &str = "/var/tmp/localix-twin";
/// The screen's output, as the Virtualization framework's virtio screen names it to X.
pub const OUTPUT: &str = "Virtual-1";
/// Xfce's workspaces in the image: each keeps its own wallpaper.
const WORKSPACES: u32 = 4;

/// Linux.
#[derive(Clone, Copy, Debug, Default)]
pub struct Linux;

/// One `xfconf-query` setting, made when missing.
fn xfconf(
    id: &str,
    what: &str,
    (channel, property): (&str, &str),
    (kind, value): (&str, &str),
) -> Step {
    Step::run(
        id,
        what,
        &[
            "xfconf-query",
            "--create",
            "-c",
            channel,
            "-p",
            property,
            "-t",
            kind,
            "-s",
            value,
        ],
    )
}

impl OsStyle for Linux {
    fn os(&self) -> Os {
        Os::Linux
    }

    fn packages(&self, names: &[String]) -> Result<Vec<Step>, Failure> {
        let mut argv: Vec<String> = [
            "sudo",
            "-n",
            "env",
            "DEBIAN_FRONTEND=noninteractive",
            "apt-get",
            "install",
            "-y",
            "--no-install-recommends",
        ]
        .map(str::to_owned)
        .to_vec();
        argv.extend(names.iter().cloned());
        Ok(vec![
            Step::run(
                "packages-update",
                "update the package lists",
                &["sudo", "-n", "apt-get", "update"],
            ),
            Step {
                id: "packages".into(),
                what: format!("install {} with apt", names.join(", ")),
                action: Action::Argv(argv),
            },
        ])
    }

    fn appearance(&self, a: Appearance) -> Result<Vec<Step>, Failure> {
        let theme = match a {
            Appearance::Dark => "Adwaita-dark",
            Appearance::Light => "Adwaita",
        };
        Ok(vec![xfconf(
            "appearance",
            "the theme",
            ("xsettings", "/Net/ThemeName"),
            ("string", theme),
        )])
    }

    fn wallpaper(&self, w: &Wallpaper) -> Result<Vec<Step>, Failure> {
        let (source, ext) = match w {
            Wallpaper::Color(c) => (Source::Color(c.clone()), "png".to_owned()),
            Wallpaper::Path(p) => (Source::Path(p.clone()), image_extension(p)),
        };
        let to = format!("{WALLPAPER_DIR}/wallpaper.{ext}");
        let mut steps = vec![Step {
            id: "wallpaper-image".into(),
            what: "put the wallpaper image in".into(),
            action: Action::Put {
                source,
                to: to.clone(),
            },
        }];
        for n in 0..WORKSPACES {
            let p = format!("/backdrop/screen0/monitor{OUTPUT}/workspace{n}/last-image");
            steps.push(xfconf(
                &format!("wallpaper-set-{n}"),
                &format!("set the wallpaper of workspace {}", n + 1),
                ("xfce4-desktop", &p),
                ("string", &to),
            ));
        }
        Ok(steps)
    }

    fn desktop_icons(&self, shown: bool) -> Result<Vec<Step>, Failure> {
        // Xfce's icon styles: 0 none, 2 files and launchers.
        Ok(vec![xfconf(
            "desktop",
            "the desktop's icons",
            ("xfce4-desktop", "/desktop-icons/style"),
            ("int", if shown { "2" } else { "0" }),
        )])
    }

    fn resolution(&self, r: Resolution) -> Result<Vec<Step>, Failure> {
        let mode = format!("{}x{}", r.width, r.height);
        Ok(vec![Step::run(
            "resolution",
            "the screen's mode",
            &["xrandr", "--output", OUTPUT, "--mode", &mode],
        )])
    }
}
