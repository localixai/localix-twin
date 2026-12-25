//! An iOS twin's device (docs/CONTRACT.md T61): Xcode's `simctl` run on the twin's own device set
//! in `vm/devices`, so the device is the twin's alone and stays out of Xcode's list. Xcode is the
//! selected one (`xcode-select -p`) when it has `simctl`, else the newest in `/Applications`.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_core::sim_catalog::{self, Pick};

/// The device set's folder in `vm/`.
pub const SET: &str = "devices";
/// The file in `vm/` holding the device's UDID.
pub const UDID: &str = "udid";

const SIMCTL: &str = "usr/bin/simctl";

/// What SpringBoard posts, and sets the state of, once it has started: the home screen is up.
const STARTED: &str = "com.apple.springboard.finishedstartup";

/// How long the home screen may take after the system has booted.
const HOME: Duration = Duration::from_secs(120);

fn engine(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {e}"))
}

fn selected() -> Option<PathBuf> {
    let out = Command::new("/usr/bin/xcode-select")
        .arg("-p")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let dir = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    dir.join(SIMCTL).is_file().then_some(dir)
}

/// Xcode's developer folder.
///
/// # Errors
/// `not_found` when there is no Xcode with `simctl`.
pub fn developer() -> Result<PathBuf, Failure> {
    // `$DEVELOPER_DIR`, when set, is the one Xcode: the person chose it.
    if let Some(d) = std::env::var_os("DEVELOPER_DIR").filter(|d| !d.is_empty()) {
        let d = PathBuf::from(d);
        return if d.join(SIMCTL).is_file() {
            Ok(d)
        } else {
            Err(Failure::new(
                Code::NotFound,
                format!("no simctl in $DEVELOPER_DIR ({})", d.display()),
            ))
        };
    }
    if let Some(d) = selected() {
        return Ok(d);
    }
    let mut found: Vec<PathBuf> = fs::read_dir("/Applications")
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path().join("Contents/Developer"))
        .filter(|d| d.join(SIMCTL).is_file() && d.to_string_lossy().contains("/Xcode"))
        .collect();
    found.sort();
    found.pop().ok_or_else(|| {
        Failure::new(
            Code::NotFound,
            "an iOS twin needs Xcode: install it from the App Store or developer.apple.com",
        )
    })
}

/// Runs `simctl` of `developer` with `args`; what it printed.
///
/// # Errors
/// `engine` when it cannot run or fails.
pub fn simctl(developer: &Path, args: &[&str]) -> Result<String, Failure> {
    let out = Command::new(developer.join(SIMCTL))
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| engine("cannot run simctl", e))?;
    if !out.status.success() {
        return Err(Failure::new(
            Code::Engine,
            format!(
                "simctl {}: {}",
                args.first().copied().unwrap_or_default(),
                String::from_utf8_lossy(&out.stderr).trim()
            ),
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn set(vm: &Path) -> String {
    vm.join(SET).to_string_lossy().into_owned()
}

/// The device in `vm`'s set.
///
/// # Errors
/// `engine` when the twin has none.
pub fn udid(vm: &Path) -> Result<String, Failure> {
    fs::read_to_string(vm.join(UDID))
        .map(|s| s.trim().to_owned())
        .map_err(|e| engine("the twin has no simulator device", e))
}

/// Picks the device type named, or the default, on the newest iOS runtime.
///
/// # Errors
/// As [`sim_catalog::pick`], or when `simctl` fails.
pub fn pick(developer: &Path, want: Option<&str>) -> Result<Pick, Failure> {
    sim_catalog::pick(&simctl(developer, &["list", "runtimes", "-j"])?, want)
}

/// Makes the twin's device set in `vm` with one device of `pick`, and records its UDID.
///
/// # Errors
/// `engine` when the folder or the device cannot be made.
pub fn create(developer: &Path, vm: &Path, pick: &Pick) -> Result<String, Failure> {
    fs::create_dir_all(vm.join(SET)).map_err(|e| engine("cannot make the device set", e))?;
    let udid = simctl(
        developer,
        &[
            "--set",
            &set(vm),
            "create",
            "twin",
            &pick.device_type,
            &pick.runtime,
        ],
    )?;
    fs::write(vm.join(UDID), format!("{udid}\n"))
        .map_err(|e| engine("cannot write the udid", e))?;
    Ok(udid)
}

/// Boots the twin's device and waits until it has finished booting.
///
/// # Errors
/// `engine` when it does not boot.
pub fn boot(developer: &Path, vm: &Path) -> Result<String, Failure> {
    let udid = udid(vm)?;
    let set = set(vm);
    match simctl(developer, &["--set", &set, "boot", &udid]) {
        Ok(_) => {}
        Err(e) if e.message.contains("current state: Booted") => {}
        Err(e) => return Err(e),
    }
    simctl(developer, &["--set", &set, "bootstatus", &udid, "-b"])?;
    home(developer, &set, &udid)?;
    Ok(udid)
}

/// Turns the booted device in `vm` dark once, on its first start (the lab's look; a twin made
/// later from it keeps it). Best effort: a failure is only written to `log`, and the mark is
/// written either way, so a failed attempt is not paid at every start.
pub fn golden_once(developer: &Path, vm: &Path, udid: &str, log: &mut impl Write) {
    let mark = vm.join(GOLDEN_MARK);
    if mark.exists() {
        return;
    }
    let set = set(vm);
    match simctl(
        developer,
        &["--set", &set, "ui", udid, "appearance", "dark"],
    ) {
        Ok(_) => {
            let _ = writeln!(log, "golden: dark");
        }
        Err(e) => {
            let _ = writeln!(log, "golden: skipped: {}", e.message);
        }
    }
    let _ = fs::write(&mark, "");
}

/// In the twin's folder: the golden settings are in.
const GOLDEN_MARK: &str = "localix-golden";

/// Whether SpringBoard says it has started.
fn started(developer: &Path, set: &str, udid: &str) -> Result<bool, Failure> {
    let said = simctl(
        developer,
        &["--set", set, "spawn", udid, "notifyutil", "-g", STARTED],
    )?;
    Ok(said.split_whitespace().last().is_some_and(|v| v != "0"))
}

/// Waits until SpringBoard has started. A waiter for its notification starts first, then the
/// state is read, so a notification between the two is not missed; the system's own boot
/// (`bootstatus`) ends seconds before the home screen is drawn.
fn home(developer: &Path, set: &str, udid: &str) -> Result<(), Failure> {
    let mut waiter = Command::new(developer.join(SIMCTL))
        .args(["--set", set, "spawn", udid, "notifyutil", "-1", STARTED])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| engine("cannot run simctl", e))?;
    let pid = nix::unistd::Pid::from_raw(i32::try_from(waiter.id()).unwrap_or(0));
    let stop = || {
        let _ = nix::sys::signal::kill(pid, nix::sys::signal::Signal::SIGKILL);
    };
    let (tx, rx) = channel();
    crate::emulator_boot::go("springboard-wait", move || {
        let _ = tx.send(waiter.wait());
    });
    if started(developer, set, udid)? {
        stop();
        return Ok(());
    }
    if rx.recv_timeout(HOME).is_err() {
        stop();
    }
    if started(developer, set, udid)? {
        return Ok(());
    }
    Err(Failure::new(
        Code::Timeout,
        "the iOS home screen did not come up",
    ))
}

/// Puts `text` on the clipboard of the device in `vm`.
///
/// # Errors
/// `engine` when `simctl` fails.
pub fn copy(developer: &Path, vm: &Path, text: &str) -> Result<(), Failure> {
    let mut child = Command::new(developer.join(SIMCTL))
        .args(["--set", &set(vm), "pbcopy", &udid(vm)?])
        .env("LC_ALL", "en_US.UTF-8")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| engine("cannot run simctl", e))?;
    let written = child
        .stdin
        .take()
        .map_or(Ok(()), |mut i| i.write_all(text.as_bytes()));
    let status = child.wait().map_err(|e| engine("simctl pbcopy", e))?;
    written.map_err(|e| engine("simctl pbcopy", e))?;
    if !status.success() {
        return Err(engine("simctl pbcopy", status));
    }
    Ok(())
}

/// Shuts down whatever runs in `vm`'s set, without asking whether anything does: a runner killed
/// while it booted leaves its device running with no record of it. Best effort.
pub fn shutdown_all(vm: &Path) {
    if vm.join(SET).is_dir()
        && let Ok(developer) = developer()
    {
        let _ = simctl(&developer, &["--set", &set(vm), "shutdown", "all"]);
    }
}

/// Shuts the twin's device down; a device already shut down is no failure.
///
/// # Errors
/// `engine` when `simctl` fails otherwise.
pub fn shutdown(developer: &Path, vm: &Path) -> Result<(), Failure> {
    let udid = udid(vm)?;
    match simctl(developer, &["--set", &set(vm), "shutdown", &udid]) {
        Ok(_) => Ok(()),
        Err(e) if e.message.contains("current state: Shutdown") => Ok(()),
        Err(e) => Err(e),
    }
}
