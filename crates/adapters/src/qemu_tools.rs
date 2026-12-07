//! The programs the `qemu` engine runs (docs/CONTRACT.md T58, T62), found on the `PATH` the app
//! read: `qemu-system-aarch64` with the Arm firmware it ships beside it, `qemu-img` and
//! `wimlib-imagex`. An install with one missing runs `brew install qemu wimlib` itself and says so;
//! asking for the image is the consent.

use std::path::{Path, PathBuf};
use std::process::Command;
use twin_core::code::{Code, Failure};

/// What brings the programs.
pub const BREW_INSTALL: &str = "brew install qemu wimlib";

/// QEMU and its firmware, what every start needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Qemu {
    /// `qemu-system-aarch64`.
    pub system: PathBuf,
    /// The Arm firmware, read-only.
    pub firmware: PathBuf,
    /// The firmware's empty variables, a new machine's `vars.fd`.
    pub vars: PathBuf,
}

/// Everything an install runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tools {
    /// QEMU.
    pub qemu: Qemu,
    /// `qemu-img`.
    pub img: PathBuf,
    /// `wimlib-imagex`.
    pub wimlib: PathBuf,
}

/// The program `name` in the first folder of `path` holding it.
#[must_use]
pub fn find(path: &str, name: &str) -> Option<PathBuf> {
    path.split(':')
        .filter(|d| !d.is_empty())
        .map(|d| Path::new(d).join(name))
        .find(|p| p.is_file())
}

/// QEMU on `path`, and the firmware in `../share/qemu` beside it.
///
/// # Errors
/// `engine` naming what is missing and what brings it.
pub fn qemu(path: &str) -> Result<Qemu, Failure> {
    let missing = |what: &str| {
        Failure::new(
            Code::Engine,
            format!("{what} not found: `{BREW_INSTALL}` brings it"),
        )
    };
    let system = find(path, "qemu-system-aarch64").ok_or_else(|| missing("qemu-system-aarch64"))?;
    let share = system
        .parent()
        .map(|bin| bin.join("../share/qemu"))
        .unwrap_or_default();
    let firmware = share.join("edk2-aarch64-code.fd");
    if !firmware.is_file() {
        return Err(missing(&format!("the firmware {}", firmware.display())));
    }
    Ok(Qemu {
        system,
        vars: share.join("edk2-arm-vars.fd"),
        firmware,
    })
}

fn all(path: &str) -> Result<Tools, Failure> {
    let need = |name: &str| {
        find(path, name).ok_or_else(|| {
            Failure::new(
                Code::Engine,
                format!("{name} not found: `{BREW_INSTALL}` brings it"),
            )
        })
    };
    Ok(Tools {
        qemu: qemu(path)?,
        img: need("qemu-img")?,
        wimlib: need("wimlib-imagex")?,
    })
}

/// Every program an install runs, brought by Homebrew when one is missing (T58).
///
/// # Errors
/// `engine` naming `brew install qemu wimlib` when one is missing and there is no `brew`, or it
/// failed.
pub fn ensure(path: &str, say: &dyn Fn(&str)) -> Result<Tools, Failure> {
    if let Ok(t) = all(path) {
        return Ok(t);
    }
    let Some(brew) = find(path, "brew") else {
        return Err(Failure::new(
            Code::Engine,
            format!(
                "QEMU and wimlib are needed and there is no Homebrew to bring them: install Homebrew, then `{BREW_INSTALL}`"
            ),
        ));
    };
    say(&format!(
        "running `{BREW_INSTALL}`: QEMU and wimlib are missing"
    ));
    let status = Command::new(&brew)
        .args(["install", "qemu", "wimlib"])
        .status()
        .map_err(|e| Failure::new(Code::Engine, format!("cannot run brew: {e}")))?;
    if !status.success() {
        return Err(Failure::new(
            Code::Engine,
            format!("`{BREW_INSTALL}` failed ({status})"),
        ));
    }
    all(path)
}
