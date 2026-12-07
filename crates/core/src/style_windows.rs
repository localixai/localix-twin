//! The Windows strategy for styling (docs/CONTRACT.md T56, §11), run as the signed-in user: each
//! step a program and its arguments, never a PowerShell string built from profile text (T28).
//! `winget` installs packages, `reg.exe` sets the apps' and the system's theme and the wallpaper
//! by policy (as an unactivated Windows allows), and the agent's `display` op sets the resolution
//! in pixels (T64). The accent, the dock, the desktop's icons, the clock and the services are
//! macOS's or Linux's and not supported.

use crate::code::Failure;
use crate::plan::{Action, OsStyle, Source, Step, image_extension};
use crate::profile::{Appearance, Resolution, Wallpaper};
use crate::record::Os;

/// The agent in the guest (T64).
pub const GUEST_TWIN: &str = r"C:\Program Files\localix-twin\twin.exe";
/// Where a wallpaper is put in.
const WALLPAPER_DIR: &str = r"C:\Users\twin\AppData\Local\localix-twin";
/// The user's theme.
const PERSONALIZE: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
/// The user's system policies, where a wallpaper set holds on an unactivated Windows.
const POLICY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Policies\System";

/// Windows.
#[derive(Clone, Copy, Debug, Default)]
pub struct Windows;

/// `reg add <key> /v <name> /t <kind> /d <value> /f`.
fn reg(id: &str, what: &str, (key, name): (&str, &str), (kind, value): (&str, &str)) -> Step {
    Step::run(
        id,
        what,
        &["reg", "add", key, "/v", name, "/t", kind, "/d", value, "/f"],
    )
}

impl OsStyle for Windows {
    fn os(&self) -> Os {
        Os::Windows
    }

    fn packages(&self, names: &[String]) -> Result<Vec<Step>, Failure> {
        Ok(names
            .iter()
            .enumerate()
            .map(|(i, id)| Step {
                id: format!("packages-{}", i + 1),
                what: format!("install {id} with winget"),
                action: Action::Argv(
                    [
                        "winget",
                        "install",
                        "--exact",
                        "--id",
                        id,
                        "--silent",
                        "--accept-package-agreements",
                        "--accept-source-agreements",
                    ]
                    .map(str::to_owned)
                    .to_vec(),
                ),
            })
            .collect())
    }

    fn appearance(&self, a: Appearance) -> Result<Vec<Step>, Failure> {
        let light = match a {
            Appearance::Dark => "0",
            Appearance::Light => "1",
        };
        Ok(vec![
            reg(
                "appearance-apps",
                "the apps' theme",
                (PERSONALIZE, "AppsUseLightTheme"),
                ("REG_DWORD", light),
            ),
            reg(
                "appearance-system",
                "the system's theme",
                (PERSONALIZE, "SystemUsesLightTheme"),
                ("REG_DWORD", light),
            ),
        ])
    }

    fn wallpaper(&self, w: &Wallpaper) -> Result<Vec<Step>, Failure> {
        let (source, ext) = match w {
            Wallpaper::Color(c) => (Source::Color(c.clone()), "png".to_owned()),
            Wallpaper::Path(p) => (Source::Path(p.clone()), image_extension(p)),
        };
        let to = format!(r"{WALLPAPER_DIR}\wallpaper.{ext}");
        Ok(vec![
            Step {
                id: "wallpaper-image".into(),
                what: "put the wallpaper image in".into(),
                action: Action::Put {
                    source,
                    to: to.clone(),
                },
            },
            reg(
                "wallpaper-set",
                "the wallpaper, by policy",
                (POLICY, "Wallpaper"),
                ("REG_SZ", &to),
            ),
            Step::run(
                "wallpaper-refresh",
                "show it now",
                &[
                    "RUNDLL32.EXE",
                    "user32.dll,UpdatePerUserSystemParameters",
                    "1",
                    "True",
                ],
            ),
        ])
    }

    fn resolution(&self, r: Resolution) -> Result<Vec<Step>, Failure> {
        let size = format!("{}x{}", r.width, r.height);
        Ok(vec![Step::run(
            "resolution",
            &format!("{size} display"),
            &[GUEST_TWIN, "guest", "display", "--set", &size],
        )])
    }
}
