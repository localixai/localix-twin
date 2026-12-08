//! Starting an `emulator` twin's device (docs/CONTRACT.md T60): free ports, the emulator started
//! on the twin's own copy of the device, its boot awaited on the lines it writes (a saved state
//! loads in about 1.5 s, a cold boot takes about 8 s), then twin's agent pushed into the guest and
//! started there (the Linux agent: Android runs a static Linux binary), reached through adb's
//! forward of a host port.

use crate::android_sdk::{self, DEVICE};
use crate::guest_bin;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;
use twin_core::code::{Code, Failure};

/// The saved state `down --suspend` writes and `up` loads.
pub const SNAPSHOT: &str = "twin";
/// Where the agent lives in the guest.
const GUEST_AGENT: &str = "/data/local/tmp/twin";
/// The port the agent listens on in the guest.
const GUEST_PORT: u16 = 7000;
/// How long a boot may take.
const BOOT: Duration = Duration::from_secs(180);

fn engine(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {e}"))
}

/// Starts a named thread; a thread that cannot start leaves its work undone, as a dropped
/// connection would.
pub(crate) fn go(name: &str, f: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new().name(name.to_owned()).spawn(f);
}

/// A free local port.
///
/// # Errors
/// `engine` when none can be bound.
pub fn free_port() -> Result<u16, Failure> {
    TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .map_err(|e| engine("no free port", e))
}

/// The console port: even, between 5554 and 5584 where adb finds emulators, with the next one
/// free too (adb's).
fn console_port() -> Result<u16, Failure> {
    (5554..=5584)
        .step_by(2)
        .find(|p| {
            TcpListener::bind(("127.0.0.1", *p)).is_ok()
                && TcpListener::bind(("127.0.0.1", p + 1)).is_ok()
        })
        .ok_or_else(|| Failure::new(Code::Engine, "sixteen emulators run already"))
}

/// A started device.
pub struct Booted {
    /// The emulator.
    pub child: Child,
    /// Its adb serial, `emulator-<console port>`.
    pub serial: String,
    /// Its control service's port.
    pub grpc: u16,
    /// Its control service's token.
    pub token: String,
}

/// Starts the device in `vm` and returns once it has booted; its lines go to `log`.
///
/// # Errors
/// `not_found` without the SDK, `engine` when it does not start or boot, `timeout`.
pub fn boot(vm: &Path, fresh: bool, log: std::fs::File) -> Result<Booted, Failure> {
    let (console, grpc) = (console_port()?, free_port()?);
    let saved = vm
        .join(format!("{DEVICE}.avd/snapshots/{SNAPSHOT}"))
        .is_dir();
    let mut cmd = Command::new(android_sdk::emulator()?);
    cmd.env("ANDROID_AVD_HOME", vm)
        .args(["-avd", DEVICE, "-no-window", "-no-audio", "-no-boot-anim"])
        .args(["-no-snapshot-save", "-grpc-use-token"])
        .args(["-grpc", &grpc.to_string(), "-port", &console.to_string()]);
    if saved && !fresh {
        cmd.args(["-snapshot", SNAPSHOT]);
    } else {
        cmd.arg("-no-snapshot-load");
    }
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| engine("cannot start the emulator", e))?;
    let (tx, rx) = mpsc::channel();
    for out in [
        child
            .stdout
            .take()
            .map(|o| Box::new(o) as Box<dyn std::io::Read + Send>),
        child
            .stderr
            .take()
            .map(|o| Box::new(o) as Box<dyn std::io::Read + Send>),
    ]
    .into_iter()
    .flatten()
    {
        let (tx, mut log) = (tx.clone(), log.try_clone().map_err(|e| engine("log", e))?);
        go("emulator-log", move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                let _ = writeln!(log, "{line}");
                let _ = tx.send(line);
            }
        });
    }
    drop((tx, log));
    let deadline = crate::clock::now() + BOOT;
    let booted = loop {
        match rx.recv_timeout(deadline.saturating_duration_since(crate::clock::now())) {
            Ok(l) if l.contains("Boot completed") || l.contains("Successfully loaded snapshot") => {
                break true;
            }
            Ok(l) if l.contains("FATAL") => break false,
            Ok(_) => {}
            Err(_) => break false,
        }
    };
    if !booted {
        let _ = child.kill();
        let _ = child.wait();
        return Err(Failure::new(
            Code::Engine,
            format!(
                "the device did not boot; see {}",
                vm.join(crate::vm_store::LOG).display()
            ),
        ));
    }
    let token = android_sdk::grpc_token(child.id())
        .ok_or_else(|| Failure::new(Code::Engine, "the emulator wrote no control token"))?;
    Ok(Booted {
        child,
        serial: format!("emulator-{console}"),
        grpc,
        token,
    })
}

/// adb on `serial` with `args`; its output.
///
/// # Errors
/// `engine` when adb fails.
pub fn adb(serial: &str, args: &[&str]) -> Result<String, Failure> {
    let out = Command::new(android_sdk::adb()?)
        .args(["-s", serial])
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| engine("cannot run adb", e))?;
    if !out.status.success() {
        return Err(Failure::new(
            Code::Engine,
            format!(
                "adb {}: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr).trim()
            ),
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Puts the agent into the guest, starts it there (a saved state may hold it running already:
/// a second one finds the port taken and exits), and forwards a host port to it; the port.
///
/// # Errors
/// `not_found` without the Linux agent, `engine` when adb fails.
pub fn start_agent(serial: &str, agent: Option<&str>) -> Result<u16, Failure> {
    let bin: PathBuf = guest_bin::linux_agent(agent)?;
    let bin = bin.to_string_lossy();
    // After a saved state loads, adb takes a moment to see the device again; it waits itself.
    adb(serial, &["wait-for-device"])?;
    // A saved state holds the agent it ran with: stopped first, so the one pushed now (perhaps
    // newer) takes the port and its file is not busy.
    adb(serial, &["shell", "kill $(pidof twin) 2>/dev/null; true"])?;
    adb(serial, &["push", &bin, GUEST_AGENT])?;
    adb(
        serial,
        &[
            "shell",
            &format!(
                "chmod 755 {GUEST_AGENT}; setsid {GUEST_AGENT} guest serve --listen tcp://127.0.0.1:{GUEST_PORT} </dev/null >/dev/null 2>&1 &"
            ),
        ],
    )?;
    adb(serial, &["forward", "tcp:0", &format!("tcp:{GUEST_PORT}")])?
        .parse()
        .map_err(|e| engine("adb forward answered no port", e))
}
