//! Where the agent a Linux or Windows guest runs is found on this Mac (docs/CONTRACT.md T54, T64):
//! `twin` built for `aarch64-unknown-linux-musl`, one static binary, or for
//! `aarch64-pc-windows-gnullvm`. A release carries each beside `twin` (`twin-linux-arm64`,
//! `twin-windows-arm64.exe`); a checkout builds it with `scripts/guest-linux` or
//! `scripts/guest-windows` into Cargo's target folder, beside the host's own build; the app may name
//! one anywhere (`$TWIN_GUEST_LINUX`, `$TWIN_GUEST_WINDOWS`, read by the app).

use std::path::{Path, PathBuf};
use twin_core::code::{Code, Failure};

/// The release's name for it.
pub const RELEASED: &str = "twin-linux-arm64";
/// The release's name for the Windows agent.
pub const RELEASED_WINDOWS: &str = "twin-windows-arm64.exe";

/// One guest's build: the release's name, the target and the binary's name in Cargo's folder.
type Build = (&'static str, &'static str, &'static str);
const LINUX: Build = (RELEASED, "aarch64-unknown-linux-musl", "twin");
const WINDOWS: Build = (RELEASED_WINDOWS, "aarch64-pc-windows-gnullvm", "twin.exe");

/// Where to look, in order, for a `twin` at `exe` with `env` the variable's value.
#[must_use]
pub fn candidates(exe: &Path, env: Option<&str>) -> Vec<PathBuf> {
    candidates_of(LINUX, exe, env)
}

fn candidates_of((released, triple, bin): Build, exe: &Path, env: Option<&str>) -> Vec<PathBuf> {
    let dir = exe.parent().unwrap_or_else(|| Path::new("."));
    let mut out: Vec<PathBuf> = env.into_iter().map(PathBuf::from).collect();
    out.push(dir.join(released));
    out.push(dir.join("../share/localix-twin").join(released));
    // target/<profile>/twin → target/<triple>/<profile>/<bin>
    if let (Some(profile), Some(target)) = (dir.file_name(), dir.parent()) {
        out.push(target.join(triple).join(profile).join(bin));
    }
    out
}

/// The Windows agent (T64): `named` when given, else the first of its candidates that exists.
///
/// # Errors
/// `engine` when none is found, naming where it is looked for.
pub fn windows_agent(named: Option<&str>) -> Result<PathBuf, Failure> {
    let exe = std::env::current_exe()
        .map_err(|e| Failure::new(Code::Engine, format!("cannot find this twin: {e}")))?;
    candidates_of(WINDOWS, &exe, named)
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| {
            Failure::new(
                Code::Engine,
                format!(
                    "no Windows agent beside {}: install twin from a release (it carries \
                     {RELEASED_WINDOWS}), run scripts/guest-windows in a checkout, or name one \
                     with TWIN_GUEST_WINDOWS",
                    exe.display()
                ),
            )
        })
}

/// The Linux agent: `named` when given, else the first of [`candidates`] that exists.
///
/// # Errors
/// `engine` when none is found, saying how to get one.
pub fn linux_agent(named: Option<&str>) -> Result<PathBuf, Failure> {
    let exe = std::env::current_exe()
        .map_err(|e| Failure::new(Code::Engine, format!("cannot find this twin: {e}")))?;
    candidates(&exe, named)
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| {
            Failure::new(
                Code::Engine,
                format!(
                    "no Linux agent beside {}: install twin from a release (it carries {RELEASED}), \
                     run scripts/guest-linux in a checkout, or name one with TWIN_GUEST_LINUX",
                    exe.display()
                ),
            )
        })
}

#[cfg(test)]
#[path = "guest_bin_tests.rs"]
mod tests;
