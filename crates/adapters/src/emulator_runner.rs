//! An `emulator` twin's runner (`twin run <name>`, docs/CONTRACT.md T60): it boots the device,
//! starts the agent in it, serves the twin's screen (`screen_bridge`), records the run's
//! endpoints and lives until the emulator exits. `down` speaks to it through a control socket in
//! the twin's folder (`stop`, `suspend`, `kill`) and hears back once the emulator has exited.

use crate::emulator_boot::{self, Booted, SNAPSHOT, go};
use crate::engine::Down;
use crate::grpc_curl::Input;
use crate::grpc_curl::Service;
use crate::screen_bridge::{self, Bridge, Controls, Screen};
use crate::vm_store::{self, CONTROL, LOG};
use crate::vz_runner::Options;
use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use twin_core::bundle::RunRecord;
use twin_core::code::{Code, Failure};
use twin_core::emulator_wire::{Pointer, key_event};
use twin_core::screen_diff;

/// How long a stop may take before the emulator is killed.
const STOP: Duration = Duration::from_secs(20);

fn engine(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {e}"))
}

/// One client's input to the emulator: its pointer's buttons, and the emulator's input stream.
struct AndroidControls {
    pointer: Pointer,
    input: Arc<Mutex<Input>>,
}

impl AndroidControls {
    fn send(&self, event: &[u8]) -> Result<(), Failure> {
        self.input
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .send(event)
    }
}

impl Controls for AndroidControls {
    fn key(&mut self, down: bool, sym: u32) -> Result<(), Failure> {
        key_event(down, sym).map_or(Ok(()), |e| self.send(&e))
    }

    fn pointer(&mut self, mask: u8, x: u16, y: u16, _: (u16, u16)) -> Result<(), Failure> {
        for event in self.pointer.event(mask, x, y) {
            self.send(&event)?;
        }
        Ok(())
    }
}

/// Whether the emulator has exited, for the ones waiting on a stop.
#[derive(Default)]
struct Exited {
    done: Mutex<bool>,
    cv: Condvar,
}

impl Exited {
    fn set(&self) {
        *self
            .done
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = true;
        self.cv.notify_all();
    }

    /// Waits up to `within`; whether it exited.
    fn wait(&self, within: Duration) -> bool {
        let g = self
            .done
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *self
            .cv
            .wait_timeout_while(g, within, |d| !*d)
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .0
    }
}

/// How long the screen may stay blank after the boot completed (the launcher draws a few seconds
/// later on a cold boot); past it, the twin is ready as it is.
const DRAWN: Duration = Duration::from_secs(30);

/// Runs the twin whose device is in `vm` until its emulator exits; `on_run` hears the endpoints.
///
/// # Errors
/// `engine` when it runs already, then the boot's, the agent's or `on_run`'s failure.
pub fn run(
    vm: &Path,
    opts: &Options,
    on_run: impl FnOnce(&RunRecord) -> Result<(), Failure>,
) -> Result<(), Failure> {
    if vm_store::running(vm).is_some() {
        return Err(Failure::new(Code::Engine, "the twin runs already"));
    }
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(vm.join(LOG))
        .map_err(|e| engine("cannot open the runner's log", e))?;
    let mut booted = emulator_boot::boot(vm, opts.fresh, log)?;
    let served = serve(vm, &mut booted, opts.guest_linux.as_deref(), on_run);
    if served.is_err() {
        let _ = booted.child.kill();
    }
    let _ = booted.child.wait();
    vm_store::clear_run(vm);
    let _ = std::fs::remove_file(vm.join("grpc.headers"));
    served
}

fn serve(
    vm: &Path,
    booted: &mut Booted,
    guest_linux: Option<&str>,
    on_run: impl FnOnce(&RunRecord) -> Result<(), Failure>,
) -> Result<(), Failure> {
    let agent = emulator_boot::start_agent(&booted.serial, guest_linux)?;
    let service = Service::new(booted.grpc, &booted.token, vm)?;
    let screen = Arc::new(Screen::default());
    {
        let (screen, service) = (Arc::clone(&screen), service.clone());
        go("emulator-frames", move || {
            let _ = service.frames(|image| {
                screen.set(image.width, image.height, screen_diff::to_wanted(image.rgb));
                true
            });
            screen.close();
        });
    }
    screen.wait_drawn(DRAWN);
    if let Ok(mut log) = OpenOptions::new().append(true).open(vm.join(LOG)) {
        crate::android_golden::apply_once(&booted.serial, vm, &mut log);
    }
    let password = vm_store::random_password(8)?;
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| engine("no screen port", e))?;
    let port = listener
        .local_addr()
        .map_err(|e| engine("no screen port", e))?
        .port();
    let input = Arc::new(Mutex::new(service.input()?));
    let bridge = Arc::new(Bridge {
        screen,
        controls: Box::new(move || {
            Box::new(AndroidControls {
                pointer: Pointer::default(),
                input: Arc::clone(&input),
            })
        }),
        password: password.clone(),
        name: twin_core::keys::ANDROID_SCREEN,
    });
    go("screen-server", move || {
        screen_bridge::serve(&listener, &bridge)
    });
    let rec = RunRecord {
        pid: i32::try_from(std::process::id()).map_err(|e| engine("pid", e))?,
        screen: format!("vnc://:{password}@127.0.0.1:{port}"),
        agent: format!("tcp://127.0.0.1:{agent}"),
        suspendable: true,
    };
    let exited = Arc::new(Exited::default());
    let control = vm.join(CONTROL);
    let _ = std::fs::remove_file(&control);
    let listener = UnixListener::bind(&control).map_err(|e| engine("no control socket", e))?;
    {
        let (exited, serial) = (Arc::clone(&exited), booted.serial.clone());
        let pid = Pid::from_raw(i32::try_from(booted.child.id()).unwrap_or(0));
        go("control", move || {
            for conn in listener.incoming().flatten() {
                let (exited, serial) = (Arc::clone(&exited), serial.clone());
                go("control-answer", move || {
                    answer(conn, &serial, pid, &exited)
                });
            }
        });
    }
    vm_store::write_run(vm, &rec)?;
    on_run(&rec)?;
    let _ = booted.child.wait();
    exited.set();
    Ok(())
}

/// One control request: stop, suspend (save the state, then stop) or kill; answered once the
/// emulator has exited.
fn answer(conn: UnixStream, serial: &str, pid: Pid, exited: &Exited) {
    let mut line = String::new();
    let mut w = match conn.try_clone() {
        Ok(w) => w,
        Err(_) => return,
    };
    if BufReader::new(conn).read_line(&mut line).is_err() {
        return;
    }
    let said = match line.trim() {
        "suspend" => emulator_boot::adb(serial, &["emu", "avd", "snapshot", "save", SNAPSHOT])
            .and_then(|_| emulator_boot::adb(serial, &["emu", "kill"]))
            .map(drop),
        "kill" => kill(pid, Signal::SIGKILL).map_err(|e| engine("kill", e)),
        _ => emulator_boot::adb(serial, &["emu", "kill"]).map(drop),
    };
    if !exited.wait(STOP) {
        let _ = kill(pid, Signal::SIGKILL);
        exited.wait(STOP);
    }
    let reply = match said {
        Ok(()) => "ok\n".to_owned(),
        Err(e) => format!("{}\n", e.message),
    };
    let _ = w.write_all(reply.as_bytes());
}

/// Asks the runner of the twin in `vm` to stop as `how` says, and waits for it.
///
/// # Errors
/// `engine` when the runner does not answer or the stop failed.
pub fn control(vm: &Path, how: Down) -> Result<(), Failure> {
    let word = match how {
        Down::Stop => "stop",
        Down::Suspend => "suspend",
        Down::Kill => "kill",
    };
    let mut s = UnixStream::connect(vm.join(CONTROL))
        .map_err(|e| engine("the twin's runner does not answer", e))?;
    s.write_all(format!("{word}\n").as_bytes())
        .map_err(|e| engine("the twin's runner does not answer", e))?;
    let mut reply = String::new();
    BufReader::new(s)
        .read_line(&mut reply)
        .map_err(|e| engine("the twin's runner did not answer", e))?;
    match reply.trim() {
        "ok" | "" => Ok(()),
        other => Err(Failure::new(Code::Engine, other.to_owned())),
    }
}
