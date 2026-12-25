//! An `emulator` twin's runner (`twin run <name>`, docs/CONTRACT.md T60): it boots the device,
//! starts the agent in it, serves the twin's screen (`screen_bridge`), records the run's
//! endpoints and lives until the emulator exits. `down` speaks to it through a control socket in
//! the twin's folder (`phone_control`) and hears back once the emulator has exited.

use crate::android_sdk::{self, DEVICE};
use crate::emulator_boot::{self, Booted, go};
use crate::emulator_left;
use crate::emulator_view::Phone;
use crate::engine::Down;
use crate::grpc_curl::Input;
use crate::grpc_curl::Service;
use crate::guest_bin;
use crate::phone_control::{Asked, Once, Requests};
use crate::run_lock::RunLock;
use crate::screen_bridge::{self, Bridge, Controls, Screen};
use crate::view_server::Viewers;
use crate::vm_store::{self, LOG};
use crate::vz_runner::Options;
use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;
use std::fs::OpenOptions;
use std::io::Write;
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex};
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

/// How long after its last client the whole screen is still read: commands that follow each other find
/// it there, and a screen nobody looks at is not copied for nothing.
const DESERTED: Duration = Duration::from_secs(5);

/// How long after a frame call ended the next one is opened.
const REOPEN: Duration = Duration::from_millis(250);

/// Reads the emulator's frames into `screen` until it exits. The call may end while the emulator
/// runs on, as its input's does, so it is opened again: a screen closed then answered nobody
/// until the twin was restarted.
fn read_frames(service: &Service, screen: &Screen, exited: &Once, vm: &Path) {
    // A call that brings nothing, again and again, is written down once.
    let mut told = false;
    loop {
        let mut brought = false;
        let ended = service.frames(|image| {
            brought = true;
            screen.set(image.width, image.height, screen_diff::to_wanted(image.rgb));
            !screen.deserted(DESERTED)
        });
        if screen.deserted(DESERTED) {
            screen.wait_wanted();
            if exited.wait(Duration::ZERO) {
                break;
            }
            continue;
        }
        if exited.wait(REOPEN) {
            break;
        }
        if (brought || !told)
            && let Ok(mut log) = OpenOptions::new().append(true).open(vm.join(LOG))
        {
            let why = ended.map_or_else(|e| e.message, |()| "the stream ended".to_owned());
            let _ = writeln!(log, "frames: {why}; opened again");
        }
        told = !brought;
    }
    screen.close();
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
    let mut hold = RunLock::take(vm)?;
    let on_run = |rec: &RunRecord| {
        on_run(rec)?;
        hold.started();
        Ok(())
    };
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(vm.join(LOG))
        .map_err(|e| engine("cannot open the runner's log", e))?;
    // Found before the emulator starts, so a missing agent costs no boot.
    let bin = guest_bin::linux_agent(opts.guest_linux.as_deref())?;
    let Booted {
        mut child,
        serial,
        grpc,
        token,
    } = emulator_boot::boot(vm, opts.fresh, log)?;
    let device = Device {
        pid: Pid::from_raw(i32::try_from(child.id()).map_err(|e| engine("pid", e))?),
        serial,
        exited: Arc::new(Once::default()),
        requests: Arc::new(Requests::default()),
    };
    let exited = Arc::clone(&device.exited);
    go("emulator-exit", move || {
        let _ = child.wait();
        exited.set();
    });
    let served = Service::new(grpc, &token, vm)
        .and_then(|service| serve(vm, &device, &service, &bin, on_run));
    if served.is_err() && !device.exited.wait(Duration::ZERO) {
        let _ = kill(device.pid, Signal::SIGKILL);
    }
    device.exited.gone();
    emulator_left::forget(vm);
    let _ = std::fs::remove_file(vm.join("grpc.headers"));
    drop(hold);
    device.requests.let_go();
    served
}

/// A booted device whose exit is watched.
struct Device {
    pid: Pid,
    serial: String,
    exited: Arc<Once>,
    requests: Arc<Requests>,
}

fn serve(
    vm: &Path,
    device: &Device,
    service: &Service,
    bin: &Path,
    on_run: impl FnOnce(&RunRecord) -> Result<(), Failure>,
) -> Result<(), Failure> {
    let agent = emulator_boot::start_agent(&device.serial, bin)?;
    let screen = Arc::new(Screen::default());
    {
        let (screen, service) = (Arc::clone(&screen), service.clone());
        let (exited, vm) = (Arc::clone(&device.exited), vm.to_owned());
        go("emulator-frames", move || {
            read_frames(&service, &screen, &exited, &vm);
        });
    }
    screen.wait_drawn(DRAWN);
    screen.on_demand();
    if let Ok(mut log) = OpenOptions::new().append(true).open(vm.join(LOG)) {
        crate::android_golden::apply_once(&device.serial, vm, &mut log);
    }
    let password = vm_store::random_password(8)?;
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| engine("no screen port", e))?;
    let port = listener
        .local_addr()
        .map_err(|e| engine("no screen port", e))?
        .port();
    let input = Arc::new(Mutex::new(service.input()?));
    let ini = std::fs::read_to_string(vm.join(format!("{DEVICE}.avd/config.ini")));
    let viewers = Viewers::serve(
        vm,
        Arc::new(Phone {
            service: service.clone(),
            input: Arc::clone(&input),
            screen: Arc::clone(&screen),
            panel: android_sdk::panel(&ini.unwrap_or_default()),
            corner: emulator_boot::corner(&device.serial),
            quarters: Arc::default(),
            viewers: AtomicU32::new(0),
        }),
    )?;
    let bridge = Arc::new(Bridge {
        screen: Arc::clone(&screen),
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
    let (exited, serial) = (Arc::clone(&device.exited), device.serial.clone());
    let (pid, own) = (device.pid, vm.to_owned());
    device
        .requests
        .serve(vm, move |how| stop(how, &own, &serial, pid, &exited))?;
    // Before anybody hears that the twin is up: from then on its work is not to be taken back.
    emulator_boot::moved_on(vm, &device.serial)?;
    vm_store::write_run(vm, &rec)?;
    on_run(&rec)?;
    device.exited.gone();
    screen.close();
    viewers.end("the twin has stopped");
    Ok(())
}

/// Does what a control request asks of the emulator; returns once it has exited, or at once when its
/// state could not be saved: it runs on then.
fn stop(how: Down, vm: &Path, serial: &str, pid: Pid, exited: &Once) -> Asked {
    if how == Down::Suspend
        && let Err(e) = emulator_boot::save(vm, serial)
        && !exited.wait(Duration::ZERO)
    {
        let why = format!("{}; the twin runs on", e.message);
        return Asked::RunsOn(Failure::new(e.code, why));
    }
    let said = match how {
        Down::Kill => kill(pid, Signal::SIGKILL).map_err(|e| engine("kill", e)),
        Down::Stop | Down::Suspend => emulator_boot::adb(serial, &["emu", "kill"]).map(drop),
    };
    if !exited.wait(STOP) {
        let _ = kill(pid, Signal::SIGKILL);
        exited.wait(STOP);
    }
    Asked::Ended(said)
}
