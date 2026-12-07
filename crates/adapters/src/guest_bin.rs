//! Where the agent a Linux guest runs is found on this Mac (docs/CONTRACT.md T54): `twin` built
//! for `aarch64-unknown-linux-musl`, one static binary. A release carries it beside `twin` as
//! `twin-linux-arm64`; a checkout builds it with `scripts/guest-linux` into Cargo's target folder,
//! beside the host's own build; the app may name one anywhere (`$TWIN_GUEST_LINUX`, read by the app).

use std::path::{Path, PathBuf};
use twin_core::code::{Code, Failure};

/// The release's name for it.
pub const RELEASED: &str = "twin-linux-arm64";

/// Where to look, in order, for a `twin` at `exe` with `env` the variable's value.
#[must_use]
pub fn candidates(exe: &Path, env: Option<&str>) -> Vec<PathBuf> {
    let dir = exe.parent().unwrap_or_else(|| Path::new("."));
    let mut out: Vec<PathBuf> = env.into_iter().map(PathBuf::from).collect();
    out.push(dir.join(RELEASED));
    out.push(dir.join("../share/localix-twin").join(RELEASED));
    // target/<profile>/twin → target/aarch64-unknown-linux-musl/<profile>/twin
    if let (Some(profile), Some(target)) = (dir.file_name(), dir.parent()) {
        out.push(
            target
                .join("aarch64-unknown-linux-musl")
                .join(profile)
                .join("twin"),
        );
    }
    out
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
