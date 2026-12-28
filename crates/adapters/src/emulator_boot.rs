//! Starting an `emulator` twin's device (docs/CONTRACT.md T60): free ports, the emulator started
//! on the twin's own copy of the device, its boot awaited on the lines it writes (a saved state
//! loads in about 1.5 s, a cold boot takes about 8 s), then twin's agent pushed into the guest and
//! started there (the Linux agent: Android runs a static Linux binary), reached through adb's
//! forward of a host port.

use crate::android_sdk::{self, DEVICE};
use crate::emulator_left;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;
use twin_core::code::{Code, Failure};

/// The saved state `down --suspend` writes and the next `up` loads, once.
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
    /// adb to it.
    pub adb: Adb,
    /// Its control service's port.
    pub grpc: u16,
    /// Its control service's token.
    pub token: String,
}

/// Where the saved state of the device in `vm` is.
fn saved(vm: &Path) -> PathBuf {
    vm.join(format!("{DEVICE}.avd/snapshots/{SNAPSHOT}"))
}

/// Removes the saved state of the device in `vm`. It holds the disk as well as the memory, so one
/// left behind takes the device back, and everything done since is lost, at the next `up`.
fn forget_saved(vm: &Path) -> Result<(), Failure> {
    match std::fs::remove_dir_all(saved(vm)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(engine("cannot remove the device's saved state", e))
        }
        Ok(()) | Err(_) => Ok(()),
    }
}

/// Gives up the saved state the running device in `vm` started from, or past: the disk moves on from
/// here. Called once nothing else of the start can fail, as a start that fails kills the emulator
/// and the next one needs the state again.
///
/// # Errors
/// `engine` when it cannot be removed.
pub fn moved_on(vm: &Path, adb: &Adb) -> Result<(), Failure> {
    if saved(vm).is_dir() {
        // The emulator removes its own part inside the disk images; the folder is what decides.
        let _ = adb.run(&["emu", "avd", "snapshot", "delete", SNAPSHOT]);
    }
    forget_saved(vm)
}

/// Saves the state of the device in `vm`, which runs on, for the next `up`. A save that fails, as on
/// a full disk, leaves nothing for that `up` to load.
///
/// # Errors
/// `engine` when it was not saved.
pub fn save(vm: &Path, adb: &Adb) -> Result<(), Failure> {
    let saved = adb
        .run(&["emu", "avd", "snapshot", "save", SNAPSHOT])
        .and_then(|said| {
            // The console's refusal comes as a line; adb itself succeeds.
            said.lines()
                .find(|l| l.starts_with("KO"))
                .map_or(Ok(()), |ko| Err(engine("saving the state", ko)))
        });
    if saved.is_err() {
        forget_saved(vm)?;
    }
    saved
}

/// Starts the device in `vm` and returns once it has booted; its lines go to `log`. A saved state it
/// started from stays until [`moved_on`].
///
/// # Errors
/// `not_found` without the SDK, `engine` when it does not start or boot, `timeout`.
pub fn boot(vm: &Path, fresh: bool, log: std::fs::File) -> Result<Booted, Failure> {
    let (console, grpc) = (console_port()?, free_port()?);
    if fresh {
        forget_saved(vm)?;
    }
    let sdk = android_sdk::sdk_of(vm)?;
    let adb = Adb {
        bin: sdk.join("platform-tools/adb"),
        serial: format!("emulator-{console}"),
    };
    // Its server makes this person's adb key when they have none, as on a Mac new to Android. The
    // device trusts the key the emulator finds as it starts, and refuses one made later.
    adb.run(&["start-server"])?;
    let mut cmd = Command::new(sdk.join("emulator/emulator"));
    // The device's system is looked for in the SDK these name first.
    cmd.env("ANDROID_HOME", &sdk)
        .env("ANDROID_SDK_ROOT", &sdk)
        .env("ANDROID_AVD_HOME", vm)
        .args(["-avd", DEVICE, "-no-window", "-no-audio", "-no-boot-anim"])
        .args(["-no-snapshot-save", "-grpc-use-token"])
        .args(["-grpc", &grpc.to_string(), "-port", &console.to_string()]);
    let settings = |at: PathBuf| std::fs::read_to_string(at).ok();
    let ini = settings(vm.join(format!("{DEVICE}.avd/config.ini"))).unwrap_or_default();
    let was = settings(saved(vm).join("hardware.ini"));
    cmd.args(android_sdk::graphics(&ini, was.as_deref()));
    if saved(vm).is_dir() {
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
    match come_up(vm, &mut child, &log) {
        Ok(token) => Ok(Booted {
            child,
            adb,
            grpc,
            token,
        }),
        // A dropped child runs on: whatever failed, the emulator ends with it.
        Err(e) => {
            let _ = child.kill();
            let _ = child.wait();
            emulator_left::forget(vm);
            Err(e)
        }
    }
}

/// Notes the emulator `child` and follows it until the device has booted; its service's token.
fn come_up(vm: &Path, child: &mut Child, log: &std::fs::File) -> Result<String, Failure> {
    emulator_left::note(vm, child.id())?;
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
    drop(tx);
    let deadline = crate::clock::now() + BOOT;
    let why = loop {
        match rx.recv_timeout(deadline.saturating_duration_since(crate::clock::now())) {
            Ok(l) if l.contains("Boot completed") || l.contains("Successfully loaded snapshot") => {
                break None;
            }
            Ok(l) => {
                if let Some(why) = twin_core::emulator_wire::fatal(&l) {
                    break Some(why.to_owned());
                }
            }
            Err(_) => break Some(format!("see {}", vm.join(crate::vm_store::LOG).display())),
        }
    };
    if let Some(why) = why {
        let said = format!("the device did not boot: {why}");
        return Err(Failure::new(Code::Engine, said));
    }
    android_sdk::grpc_token(child.id())
        .ok_or_else(|| Failure::new(Code::Engine, "the emulator wrote no control token"))
}

/// A running device as adb reaches it.
#[derive(Clone, Debug)]
pub struct Adb {
    bin: PathBuf,
    /// The device's serial, `emulator-<console port>`.
    serial: String,
}

impl Adb {
    /// Runs adb with `args`; its output.
    ///
    /// # Errors
    /// `engine` when adb fails.
    pub fn run(&self, args: &[&str]) -> Result<String, Failure> {
        let out = Command::new(&self.bin)
            .args(["-s", &self.serial])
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
}

/// Puts the agent `bin` into the guest, starts it there (a saved state may hold it running already:
/// a second one finds the port taken and exits), and forwards a host port to it; the port.
///
/// # Errors
/// `engine` when adb fails.
pub fn start_agent(adb: &Adb, bin: &Path) -> Result<u16, Failure> {
    let bin = bin.to_string_lossy();
    // After a saved state loads, adb takes a moment to see the device again; it waits itself.
    adb.run(&["wait-for-device"])?;
    // A saved state holds the agent it ran with: stopped first, so the one pushed now (perhaps
    // newer) takes the port and its file is not busy.
    adb.run(&["shell", "kill $(pidof twin) 2>/dev/null; true"])?;
    adb.run(&["push", &bin, GUEST_AGENT])?;
    adb.run(
        &[
            "shell",
            &format!(
                "chmod 755 {GUEST_AGENT}; setsid {GUEST_AGENT} guest serve --listen tcp://127.0.0.1:{GUEST_PORT} </dev/null >/dev/null 2>&1 &"
            ),
        ],
    )?;
    adb.run(&["forward", "tcp:0", &format!("tcp:{GUEST_PORT}")])?
        .parse()
        .map_err(|e| engine("adb forward answered no port", e))
}

/// How round the glass of the device behind `adb` is at its corners, in its pixels; 0 where it does not
/// say: its picture is then shown square.
#[must_use]
pub fn corner(adb: &Adb) -> u32 {
    let ask = "dumpsys display | grep -m1 -o 'RoundedCorner{[^}]*}'";
    adb.run(&["shell", ask])
        .map_or(0, |said| twin_core::view_android::corner(&said))
}
