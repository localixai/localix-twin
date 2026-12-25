//! `twin open` (docs/CONTRACT.md T67): a twin's screen in a window of this Mac, for a person to
//! work in with their own mouse and keyboard. The window is macOS's own Screen Sharing, which
//! opens any `vnc://` address; a stopped twin is started first. The address carries the screen's
//! password, so it goes to the system on standard input: in an argument every account of this Mac
//! could read it in the process table.

use crate::engine::{TwinState, Up};
use crate::twins::Twins;
use std::io::Write;
use std::process::{Command, Stdio};
use twin_core::code::{Code, Failure};
use twin_core::url::ScreenUrl;

/// Runs the script it reads on standard input; `open location` asks for no permission.
const OSASCRIPT: &str = "/usr/bin/osascript";

/// The AppleScript that opens `screen` in the program that has its scheme.
fn script(screen: &ScreenUrl) -> String {
    let quoted = screen.as_str().replace('\\', "\\\\").replace('"', "\\\"");
    format!("open location \"{quoted}\"\n")
}

fn cannot(why: impl std::fmt::Display) -> Failure {
    Failure::new(
        Code::Engine,
        format!("Screen Sharing did not open the screen: {why}"),
    )
}

/// Hands `screen` to the system, which opens it in Screen Sharing.
fn hand_over(screen: &ScreenUrl) -> Result<(), Failure> {
    let mut child = Command::new(OSASCRIPT)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(cannot)?;
    // Dropped once written: the end of its input is what starts the script.
    let written = child
        .stdin
        .take()
        .map_or(Ok(()), |mut i| i.write_all(script(screen).as_bytes()));
    let out = child.wait_with_output().map_err(cannot)?;
    if !out.status.success() {
        return Err(cannot(String::from_utf8_lossy(&out.stderr).trim()));
    }
    written.map_err(cannot)
}

impl Twins {
    /// Opens the twin's screen in a window of this Mac, starting the twin when it is stopped;
    /// answers whether it was started. `starting` is called before a start, which may take long.
    ///
    /// # Errors
    /// `unsupported` elsewhere than on a Mac, `not_found`, the engine's failure to start it, or
    /// `engine` when the window does not open.
    pub fn open(&self, name: &str, starting: &dyn Fn()) -> Result<bool, Failure> {
        let (mut rec, state) = self.show(name)?;
        if !cfg!(target_os = "macos") {
            return Err(Failure::new(
                Code::Unsupported,
                "twin open uses macOS's Screen Sharing; `twin show` gives the screen's address for a VNC viewer",
            ));
        }
        let start = state != TwinState::Running;
        if start {
            starting();
            self.up(name, &Up::default())?;
            // Every start has a new port and password.
            rec = self.record(name)?;
        }
        hand_over(&rec.screen)?;
        Ok(start)
    }
}

#[cfg(test)]
#[path = "twins_open_tests.rs"]
mod tests;
