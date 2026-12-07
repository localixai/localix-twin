//! The `qemu` runner (docs/CONTRACT.md T62-T64): the process that owns a `qemu` twin's QEMU while
//! it runs, never left to run on its own. It listens for the guest's announcement, starts QEMU
//! cold or from a state saved in its disk, takes its monitor, sets the screen's new password
//! before anyone could connect, writes `run.json` and the twin's endpoints, then waits on events:
//! QEMU's exit, or a command on `control.sock` (stop, suspend, kill; wait for the guest).

use crate::qemu_qmp::Qmp;
use crate::qemu_store::{self, BOOTED, DISK, MONITOR, READY, SUSPENDED, VARS};
use crate::vm_store::{self, CONTROL, LOG};
use crate::vz_control::{Command, Reply, serve_control};
use crate::vz_ready::Readiness;
use crate::vz_runner::{Options, free_port, listen, spawn};
use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command as Process, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;
use twin_core::bundle::RunRecord;
use twin_core::code::{Code, Failure};
use twin_core::qemu_args::{self, Paths, Phase, Ports, Start};
use twin_core::qmp_wire::{Command as Qmpc, SavedState, VncPassword};

/// How long a guest has to shut down when asked before QEMU is ended.
const SHUTDOWN: Duration = Duration::from_secs(90);
/// How long QEMU has to make its monitor socket.
const MONITOR_WAIT: Duration = Duration::from_secs(30);
/// How long a monitor command may take; saving a state takes longer.
const QMP: Duration = Duration::from_secs(10);
const SAVE: Duration = Duration::from_secs(600);
/// How long QEMU has to exit once told to.
const QUIT: Duration = Duration::from_secs(10);

pub(crate) enum Msg {
    Exited,
    /// QEMU said something happened; its exit is what ends the wait.
    Event,
    Control(Command, Reply),
}

fn engine(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {e}"))
}

/// What the next start loads (T62): nothing with `fresh`, the twin's own suspended state, the
/// image's `ready` for a clone never started, else nothing.
#[must_use]
pub fn start_of(dir: &Path, fresh: bool) -> Start {
    if fresh {
        Start::Cold
    } else if dir.join(SUSPENDED).exists() {
        Start::Saved(SavedState::Suspend)
    } else if dir.join(BOOTED).exists() {
        Start::Cold
    } else {
        Start::Saved(SavedState::Ready)
    }
}

/// The first port from 5900 up nobody listens on, for the screen (T63).
fn vnc_port() -> Result<u16, Failure> {
    (5900..6000)
        .find(|p| TcpListener::bind(("127.0.0.1", *p)).is_ok())
        .ok_or_else(|| Failure::new(Code::Engine, "no free VNC port from 5900 to 5999"))
}

/// Marks `up` at each `ready` line QEMU hands over from the guest, and answers it with
/// `answer`, the machine's token, when it has one (T64).
fn listen_ready(path: &Path, up: Arc<Readiness>, answer: Option<String>) -> Result<(), Failure> {
    let listener = listen(path)?;
    spawn("twin-ready", move || {
        for conn in listener.incoming().flatten() {
            let (up, answer) = (Arc::clone(&up), answer.clone());
            let _ = spawn("twin-ready-conn", move || {
                let mut w = conn.try_clone().ok();
                for line in BufReader::new(conn).lines().map_while(Result::ok) {
                    if line.trim() == "ready" {
                        up.mark();
                        if let (Some(w), Some(a)) = (w.as_mut(), &answer) {
                            let _ = writeln!(w, "{a}");
                        }
                    }
                }
            });
        }
    })
}

fn path_text(p: &Path) -> String {
    p.display().to_string()
}

/// Runs the `qemu` machine in `dir` until it stops, from what its marks say (`start_of`); `ready`
/// hears `run.json` once it runs.
///
/// # Errors
/// As [`run_phase`].
pub fn run(
    dir: &Path,
    opts: &Options,
    ready: impl FnOnce(&RunRecord) -> Result<(), Failure>,
) -> Result<(), Failure> {
    run_phase(dir, opts, Phase::Run(start_of(dir, opts.fresh)), ready)
}

/// Runs the `qemu` machine in `dir` for `phase` (Windows Setup, or a start) until it stops.
///
/// # Errors
/// `engine` when QEMU cannot start or fails, or another runner holds the machine; `unsupported`
/// for shared folders.
pub fn run_phase(
    dir: &Path,
    opts: &Options,
    phase: Phase,
    ready: impl FnOnce(&RunRecord) -> Result<(), Failure>,
) -> Result<(), Failure> {
    if vm_store::running(dir).is_some() {
        return Err(Failure::new(Code::Engine, "the machine is already running"));
    }
    if !opts.shares.is_empty() {
        return Err(Failure::new(
            Code::Unsupported,
            "a qemu twin shares no folders yet",
        ));
    }
    let b = vm_store::read(dir)?;
    let qemu = crate::qemu_tools::qemu(&opts.path)?;
    let start = match &phase {
        Phase::Run(s) => s.clone(),
        Phase::Setup { .. } => Start::Cold,
    };
    let (vnc, agent) = (vnc_port()?, free_port()?);
    let up = Readiness::new(false);
    let answer = crate::qemu_guest::announcement_answer(dir);
    listen_ready(&dir.join(READY), Arc::clone(&up), answer)?;
    let machine = qemu_args::Machine {
        cpus: b.cpus,
        memory_mib: b.memory_mib,
        display: (b.display.width, b.display.height),
        mac: b.mac,
    };
    let paths = Paths {
        firmware: path_text(&qemu.firmware),
        vars: path_text(&dir.join(VARS)),
        disk: path_text(&dir.join(DISK)),
        qmp: path_text(&dir.join(MONITOR)),
        ready: path_text(&dir.join(READY)),
    };
    let argv = qemu_args::argv(&machine, &paths, &Ports::new(vnc, agent)?, &phase)?;
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(LOG))
        .map_err(|e| engine("cannot open the log", e))?;
    let _ = std::fs::remove_file(dir.join(MONITOR));
    let mut child = Process::new(&qemu.system)
        .args(&argv)
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(|e| engine("the log", e))?)
        .stderr(log)
        .spawn()
        .map_err(|e| engine("cannot start QEMU", e))?;
    let pid = child.id();
    let (tx, rx) = channel::<Msg>();
    let exited = tx.clone();
    spawn("twin-qemu", move || {
        let _ = child.wait();
        let _ = exited.send(Msg::Exited);
    })?;
    let held = Held {
        dir,
        pid,
        port: agent,
        up: &up,
    };
    let (result, reply) = match held.begin(&start, vnc, tx, ready) {
        Ok(qmp) => held.serve(&qmp, &rx),
        Err(e) => {
            end(pid, &rx);
            (Err(e), None)
        }
    };
    qemu_store::clear_run(dir);
    if let Some(reply) = reply {
        reply.send(result.clone());
    }
    result
}

/// Ends QEMU for good and waits for its exit (as long as QEMU had to quit).
fn end(pid: u32, rx: &Receiver<Msg>) {
    if let Ok(p) = i32::try_from(pid) {
        let _ = kill(Pid::from_raw(p), Signal::SIGKILL);
    }
    let _ = exit_within(rx, QUIT);
}

/// Waits up to `within` for QEMU's exit; a command meanwhile hears the machine is stopping.
fn exit_within(rx: &Receiver<Msg>, within: Duration) -> bool {
    let deadline = crate::clock::now() + within;
    loop {
        match rx.recv_timeout(crate::clock::left(deadline)) {
            Ok(Msg::Exited) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return true,
            Ok(Msg::Event) => {}
            Ok(Msg::Control(_, reply)) => {
                reply.send(Err(Failure::new(Code::Engine, "the machine is stopping")));
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => return false,
        }
    }
}

/// A machine while QEMU runs.
struct Held<'a> {
    dir: &'a Path,
    pid: u32,
    port: u16,
    up: &'a Arc<Readiness>,
}

impl Held<'_> {
    /// Takes the monitor, sets the screen's password, says where the twin is.
    fn begin(
        &self,
        start: &Start,
        vnc: u16,
        tx: Sender<Msg>,
        ready: impl FnOnce(&RunRecord) -> Result<(), Failure>,
    ) -> Result<Qmp, Failure> {
        let sock = crate::qemu_wait::connect(&self.dir.join(MONITOR), self.pid, MONITOR_WAIT)?;
        let (etx, erx) = channel();
        let events = tx.clone();
        spawn("twin-qmp-events", move || {
            for _ in erx {
                let _ = events.send(Msg::Event);
            }
        })?;
        let qmp = Qmp::open(sock, etx)?;
        let bytes: [u8; 8] = vm_store::random(8)?
            .try_into()
            .map_err(|v: Vec<u8>| engine("random bytes", format!("{} of 8", v.len())))?;
        let password = VncPassword::from_random(bytes);
        qmp.call(&Qmpc::ChangeVncPassword(password.clone()), QMP)?;
        std::fs::write(self.dir.join(BOOTED), b"").map_err(|e| engine("cannot mark", e))?;
        if let Start::Saved(state) = start {
            if *state == SavedState::Suspend {
                let _ = std::fs::remove_file(self.dir.join(SUSPENDED));
            }
            self.ping_when_loaded()?;
        }
        serve_control(
            listen(&self.dir.join(CONTROL))?,
            tx,
            Arc::clone(self.up),
            Msg::Control,
        )?;
        let rec = RunRecord {
            pid: i32::try_from(std::process::id()).unwrap_or(i32::MAX),
            screen: format!("vnc://:{}@127.0.0.1:{vnc}", password.as_str()),
            agent: format!("tcp://127.0.0.1:{}", self.port),
            suspendable: true,
        };
        vm_store::write_run(self.dir, &rec)?;
        ready(&rec)?;
        Ok(qmp)
    }

    /// A state loaded runs its agent already, so it announces nothing: one answer to `ping`
    /// stands for the announcement, and the guest's clock is set from this Mac's.
    fn ping_when_loaded(&self) -> Result<(), Failure> {
        let up = Arc::clone(self.up);
        let to = crate::qemu_guest::endpoint(self.dir, self.port)?;
        spawn("twin-ping", move || {
            if crate::qemu_guest::wake(&to) {
                up.mark();
            }
        })
    }

    /// Waits for QEMU's exit or a command; answers what ended it and the reply still owed.
    fn serve(&self, qmp: &Qmp, rx: &Receiver<Msg>) -> (Result<(), Failure>, Option<Reply>) {
        loop {
            match rx.recv() {
                Err(_) | Ok(Msg::Exited) => return (Ok(()), None),
                Ok(Msg::Event) => {}
                Ok(Msg::Control(cmd, reply)) => match self.act(qmp, cmd, rx) {
                    Ok(()) => return (Ok(()), Some(reply)),
                    Err(e) => {
                        // A failed save leaves the machine running as it was.
                        let _ = qmp.call(&Qmpc::Cont, QMP);
                        reply.send(Err(e));
                    }
                },
            }
        }
    }

    fn act(&self, qmp: &Qmp, cmd: Command, rx: &Receiver<Msg>) -> Result<(), Failure> {
        match cmd {
            Command::Kill => {}
            Command::SaveReady => {
                qmp.call(&Qmpc::Stop, QMP)?;
                qmp.call(&Qmpc::SaveVm(SavedState::Ready), SAVE)?;
            }
            Command::Suspend => {
                qmp.call(&Qmpc::Stop, QMP)?;
                qmp.call(&Qmpc::SaveVm(SavedState::Suspend), SAVE)?;
                std::fs::write(self.dir.join(SUSPENDED), b"")
                    .map_err(|e| engine("cannot mark the saved state", e))?;
            }
            Command::Stop => {
                if !self.ask_shutdown() {
                    qmp.call(&Qmpc::SystemPowerdown, QMP)?;
                }
                if exit_within(rx, SHUTDOWN) {
                    return Ok(());
                }
            }
        }
        let _ = qmp.call(&Qmpc::Quit, QMP);
        if !exit_within(rx, QUIT) {
            end(self.pid, rx);
        }
        Ok(())
    }

    /// Asks an announced guest's agent to shut Windows down; whether it took the request.
    fn ask_shutdown(&self) -> bool {
        if !self.up.wait(Duration::ZERO) {
            return false;
        }
        crate::qemu_guest::endpoint(self.dir, self.port)
            .is_ok_and(|to| crate::qemu_guest::ask_shutdown(&to))
    }
}
