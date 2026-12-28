//! Xcode on this Mac (docs/CONTRACT.md T61, T69): which one the iPhone twins use, whether it is
//! whole, whether its licence is accepted and its first launch done, and the iOS it runs. Only a
//! person signed in with Apple can get Xcode; what needs an administrator is asked by the system's
//! own dialog, so no password ever comes through here.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_core::sim_catalog;

const SIMCTL: &str = "usr/bin/simctl";
const XCODEBUILD: &str = "usr/bin/xcodebuild";

/// Where this Mac keeps what an iPhone twin is made of; the tests give folders of their own.
pub(crate) struct Xcode {
    /// `$DEVELOPER_DIR`, the one Xcode when it is set: the person chose it.
    pub(crate) chosen: Option<PathBuf>,
    /// Whether `xcode-select` is asked for the Xcode it names.
    pub(crate) selects: bool,
    /// Where applications are.
    pub(crate) apps: PathBuf,
    /// The program that brings up the administrator's dialog.
    pub(crate) osascript: PathBuf,
}

fn engine(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {e}"))
}

/// `text` as one word of a shell's command line.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

impl Xcode {
    /// This Mac's own.
    pub(crate) fn here() -> Self {
        Self {
            chosen: std::env::var_os("DEVELOPER_DIR")
                .filter(|d| !d.is_empty())
                .map(PathBuf::from),
            selects: true,
            apps: PathBuf::from("/Applications"),
            osascript: PathBuf::from("/usr/bin/osascript"),
        }
    }

    fn selected(&self) -> Option<PathBuf> {
        if !self.selects {
            return None;
        }
        let out = Command::new("/usr/bin/xcode-select")
            .arg("-p")
            .stdin(Stdio::null())
            .output()
            .ok()?;
        let dir = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
        dir.join(SIMCTL).is_file().then_some(dir)
    }

    /// The Xcodes among the applications, by their names.
    fn installed(&self) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = fs::read_dir(&self.apps)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                name.starts_with("Xcode") && name.ends_with(".app")
            })
            .map(|e| e.path())
            .collect();
        found.sort();
        found
    }

    /// Xcode's developer folder.
    ///
    /// # Errors
    /// `not_found` when there is no Xcode with `simctl`.
    pub(crate) fn developer(&self) -> Result<PathBuf, Failure> {
        if let Some(d) = &self.chosen {
            return if d.join(SIMCTL).is_file() {
                Ok(d.clone())
            } else {
                Err(Failure::new(
                    Code::NotFound,
                    format!("no simctl in $DEVELOPER_DIR ({})", d.display()),
                ))
            };
        }
        self.selected()
            .or_else(|| {
                // One still being copied has no version yet, or not the tools.
                self.installed()
                    .into_iter()
                    .filter(|app| app.join("Contents/version.plist").is_file())
                    .map(|app| app.join("Contents/Developer"))
                    .rfind(|d| d.join(SIMCTL).is_file() && d.join(XCODEBUILD).is_file())
            })
            .ok_or_else(|| {
                Failure::new(
                    Code::NotFound,
                    "an iOS twin needs Xcode: `twin setup ios` says how it comes",
                )
            })
    }

    /// The folders in which Xcode appears, from the applications' own down to its tools: a change in
    /// one of them is Xcode coming.
    pub(crate) fn appears_in(&self) -> Vec<PathBuf> {
        let inside = [
            "",
            "Contents",
            "Contents/Developer",
            "Contents/Developer/usr/bin",
        ];
        let apps = self.installed();
        let within = apps.iter().flat_map(|a| inside.map(|i| a.join(i)));
        [self.apps.clone()].into_iter().chain(within).collect()
    }

    /// Asks for Xcode's licence to be accepted and its first launch done, by the system's own
    /// administrator dialog; returns once they are.
    ///
    /// # Errors
    /// `consent` when the dialog was closed, `engine` when Xcode refused.
    pub(crate) fn accept(&self, developer: &Path) -> Result<(), Failure> {
        let xcodebuild = quoted(&developer.join(XCODEBUILD).to_string_lossy());
        let command = format!("{xcodebuild} -license accept && {xcodebuild} -runFirstLaunch");
        let script = "on run argv\n\
             do shell script (item 1 of argv) with prompt \"Localix Twin wants to accept Xcode's \
             license and finish its first launch.\" with administrator privileges\n\
             end run";
        let out = Command::new(&self.osascript)
            .args(["-e", script, &command])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| engine("cannot ask for an administrator", e))?;
        if out.status.success() {
            return Ok(());
        }
        let why = String::from_utf8_lossy(&out.stderr);
        // AppleScript's number for a dialog that was closed.
        if why.contains("-128") {
            return Err(Failure::new(
                Code::Consent,
                "macOS asked for an administrator and was told no",
            ));
        }
        Err(engine("Xcode's first launch", why.trim()))
    }
}

/// Xcode's developer folder on this Mac.
///
/// # Errors
/// As [`Xcode::developer`].
pub fn developer() -> Result<PathBuf, Failure> {
    Xcode::here().developer()
}

/// Starts `program` of `developer` with `args`; what it printed comes over the channel once it ends
/// well, and nothing when it does not.
fn asked(developer: &Path, program: &str, args: &[&str]) -> Receiver<String> {
    let (tx, rx) = channel();
    let child = Command::new(developer.join(program))
        .args(args)
        .env("DEVELOPER_DIR", developer)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    if let Ok(mut child) = child {
        crate::emulator_boot::go("xcode-says", move || {
            let mut said = String::new();
            let read = child
                .stdout
                .take()
                .map(|mut out| out.read_to_string(&mut said));
            if child.wait().is_ok_and(|s| s.success()) && matches!(read, Some(Ok(_))) {
                let _ = tx.send(said);
            }
        });
    }
    rx
}

/// How the Xcode in one developer folder stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stands {
    /// Its licence is accepted and its first launch done.
    pub(crate) accepted: bool,
    /// It has an iOS a simulator can be made for.
    pub(crate) runs_ios: bool,
}

/// Asks the Xcode in `developer` how it stands, all at once and for `within` at most: what does not
/// answer by then is not known to be there.
pub(crate) fn stands(developer: &Path, within: Duration) -> Stands {
    let license = asked(developer, XCODEBUILD, &["-license", "check"]);
    let launched = asked(developer, XCODEBUILD, &["-checkFirstLaunchStatus"]);
    let runtimes = asked(developer, SIMCTL, &["list", "runtimes", "-j"]);
    let deadline = crate::clock::now() + within;
    let said = |rx: &Receiver<String>| rx.recv_timeout(crate::clock::left(deadline)).ok();
    let accepted = said(&license).is_some() && said(&launched).is_some();
    let runs_ios =
        accepted && said(&runtimes).is_some_and(|json| sim_catalog::pick(&json, None).is_ok());
    Stands { accepted, runs_ios }
}

/// Has the Xcode in `developer` bring its newest iOS; `heard` hears the bytes here and in all.
///
/// # Errors
/// `engine` with Xcode's own last words.
pub(crate) fn bring_ios(developer: &Path, mut heard: impl FnMut(u64, u64)) -> Result<(), Failure> {
    let mut child = Command::new(developer.join(XCODEBUILD))
        .args(["-downloadPlatform", "iOS"])
        .env("DEVELOPER_DIR", developer)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| engine("cannot run xcodebuild", e))?;
    let (tx, errors) = channel();
    if let Some(mut err) = child.stderr.take() {
        crate::emulator_boot::go("xcode-errors", move || {
            let mut said = String::new();
            let _ = err.read_to_string(&mut said);
            let _ = tx.send(said);
        });
    }
    let mut last = String::new();
    if let Some(out) = child.stdout.take() {
        // A line ends in a return when it is written over the one before.
        let (mut line, mut out) = (Vec::new(), std::io::BufReader::new(out).bytes());
        while let Some(Ok(b)) = out.next() {
            if b != b'\n' && b != b'\r' {
                line.push(b);
                continue;
            }
            let said = String::from_utf8_lossy(&std::mem::take(&mut line)).into_owned();
            if let Some((have, size)) = sim_catalog::downloaded(&said) {
                heard(have, size);
            }
            if !said.trim().is_empty() {
                last = said;
            }
        }
    }
    let ended = child.wait().map_err(|e| engine("xcodebuild", e))?;
    if ended.success() {
        return Ok(());
    }
    let errors = errors.recv().unwrap_or_default();
    let why = errors.lines().rfind(|l| !l.trim().is_empty());
    Err(engine(
        "Xcode did not bring iOS",
        why.unwrap_or(&last).trim(),
    ))
}

#[cfg(test)]
#[cfg(target_os = "macos")]
#[path = "xcode_tests.rs"]
pub(crate) mod tests;
