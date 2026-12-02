//! The runner (docs/CONTRACT.md T12): the process that holds a `vz` twin's machine while it runs.
//! It boots the machine (or restores its saved state), serves its screen over VNC on 127.0.0.1
//! with a fresh password, serves the guest agent's vsock port as `vm/agent.sock`, writes
//! `run.json` and the twin's endpoints, then waits: for the guest to stop, the machine to fail,
//! or a command on `vm/control.sock` (stop, suspend, kill). Waiting is on events, never a timer.

use crate::vm_store::{self, AGENT, CONTROL, STATE};
use std::io::{BufRead, BufReader, Write};
use std::net::{Shutdown, TcpListener};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;
use twin_core::bundle::RunRecord;
use twin_core::code::{Code, Failure};
use twin_vz::{Event, Machine};

/// The vsock port the guest agent listens on (`twin guest serve --listen vsock:7000`).
pub const AGENT_PORT: u32 = 7000;
/// How long a guest has to shut down when asked before the plug is pulled.
const SHUTDOWN: Duration = Duration::from_secs(90);

/// What a control connection asks of the runner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// Ask the guest to shut down; pull the plug if it does not in time.
    Stop,
    /// Save the machine's state, then stop; the next start resumes it.
    Suspend,
    /// Pull the plug.
    Kill,
}

impl Command {
    /// The word on the control socket.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Stop => "stop",
            Self::Suspend => "suspend",
            Self::Kill => "kill",
        }
    }

    fn parse(word: &str) -> Option<Self> {
        match word.trim() {
            "stop" => Some(Self::Stop),
            "suspend" => Some(Self::Suspend),
            "kill" => Some(Self::Kill),
            _ => None,
        }
    }
}

/// How to run.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Boot afresh even when a saved state exists (it is discarded).
    pub fresh: bool,
    /// Host folders shared with the guest, `name=path[:ro]`, seen under
    /// `/Volumes/My Shared Files/<name>`; a machine with shares cannot be suspended.
    pub shares: Vec<String>,
}

/// Reads `name=path[:ro]`.
///
/// # Errors
/// `usage` for anything else, or a folder that does not exist.
pub fn parse_share(text: &str) -> Result<twin_vz::Share, Failure> {
    let (name, rest) = text
        .split_once('=')
        .ok_or_else(|| Failure::usage(format!("--share {text:?}: name=path[:ro]")))?;
    let (path, read_only) = rest
        .strip_suffix(":ro")
        .map_or((rest, false), |p| (p, true));
    let path = PathBuf::from(path);
    if name.is_empty() || name.contains('/') || !path.is_dir() {
        return Err(Failure::usage(format!(
            "--share {text:?}: a name and an existing folder"
        )));
    }
    Ok(twin_vz::Share {
        name: name.into(),
        path,
        read_only,
    })
}

enum Msg {
    Vm(Event),
    Control(Command, Sender<Result<(), Failure>>),
}

fn engine(e: &twin_vz::VzError) -> Failure {
    Failure::new(Code::Engine, e.to_string())
}

fn spawn(name: &str, f: impl FnOnce() + Send + 'static) -> Result<(), Failure> {
    std::thread::Builder::new()
        .name(name.into())
        .spawn(f)
        .map(drop)
        .map_err(|e| Failure::new(Code::Engine, format!("cannot start {name}: {e}")))
}

fn listen(path: &Path) -> Result<UnixListener, Failure> {
    let _ = std::fs::remove_file(path);
    UnixListener::bind(path).map_err(|e| {
        Failure::new(
            Code::Engine,
            format!("cannot listen on {}: {e}", path.display()),
        )
    })
}

/// A port nobody listens on now, for the screen.
fn free_port() -> Result<u16, Failure> {
    TcpListener::bind(("127.0.0.1", 0))
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .map_err(|e| Failure::new(Code::Engine, format!("no free port for the screen: {e}")))
}

/// Copies both ways between two streams until either side closes.
fn pipe(a: UnixStream, b: UnixStream) {
    let (Ok(a2), Ok(b2)) = (a.try_clone(), b.try_clone()) else {
        return;
    };
    let _ = spawn("twin-pipe", move || {
        let (mut from, mut to) = (a2, b2);
        let _ = std::io::copy(&mut from, &mut to);
        let _ = to.shutdown(Shutdown::Write);
    });
    let (mut from, mut to) = (b, a);
    let _ = std::io::copy(&mut from, &mut to);
    let _ = to.shutdown(Shutdown::Write);
}

fn serve_agent(listener: UnixListener, machine: Arc<Machine>) -> Result<(), Failure> {
    spawn("twin-agent-proxy", move || {
        for conn in listener.incoming().flatten() {
            let m = Arc::clone(&machine);
            let _ = spawn("twin-agent-conn", move || {
                match m.connect(AGENT_PORT, Duration::from_secs(5)) {
                    Ok(guest) => pipe(conn, guest),
                    Err(e) => {
                        let mut c = conn;
                        let _ = writeln!(
                            c,
                            "{{\"error\":{{\"code\":\"unreachable\",\"message\":{:?}}}}}",
                            e.to_string()
                        );
                    }
                }
            });
        }
    })
}

fn serve_control(listener: UnixListener, tx: Sender<Msg>) -> Result<(), Failure> {
    spawn("twin-control", move || {
        for conn in listener.incoming().flatten() {
            let mut line = String::new();
            let Ok(read) = conn.try_clone() else { continue };
            if BufReader::new(read).read_line(&mut line).is_err() {
                continue;
            }
            let answer = match Command::parse(&line) {
                Some(cmd) => {
                    let (rtx, rrx) = channel();
                    let _ = tx.send(Msg::Control(cmd, rtx));
                    rrx.recv().unwrap_or(Ok(()))
                }
                None => Err(Failure::usage(format!(
                    "unknown command {:?}: stop, suspend or kill",
                    line.trim()
                ))),
            };
            let text = match answer {
                Ok(()) => "{\"ok\":true}".to_owned(),
                Err(f) => serde_json::json!({ "error": { "code": f.code.as_str(), "message": f.message } }).to_string(),
            };
            let mut c = conn;
            let _ = writeln!(c, "{text}");
        }
    })
}

/// Runs the machine of the bundle in `dir` until it stops. `ready` is called once it runs, with
/// what `run.json` says.
///
/// # Errors
/// `engine` when the machine cannot start or fails, and for a bundle another runner holds.
pub fn run(
    dir: &Path,
    opts: Options,
    ready: impl FnOnce(&RunRecord) -> Result<(), Failure>,
) -> Result<(), Failure> {
    if vm_store::running(dir).is_some() {
        return Err(Failure::new(Code::Engine, "the machine is already running"));
    }
    let bundle = vm_store::read(dir)?;
    let state = dir.join(STATE);
    if opts.fresh {
        let _ = std::fs::remove_file(&state);
    }
    let shares = opts
        .shares
        .iter()
        .map(|s| parse_share(s))
        .collect::<Result<Vec<_>, _>>()?;
    let suspendable = shares.is_empty();
    let restore = suspendable && state.is_file();
    let spec = vm_store::machine_spec(dir, &bundle, suspendable, shares)?;
    let (tx, rx) = channel::<Msg>();
    let (vtx, vrx) = channel::<Event>();
    let fwd = tx.clone();
    spawn("twin-vm-events", move || {
        for e in vrx {
            let _ = fwd.send(Msg::Vm(e));
        }
    })?;
    let machine = Arc::new(Machine::new(&spec, vtx).map_err(|e| engine(&e))?);
    // The screen server attaches to the display as the machine starts: it comes first.
    let (port, password) = (free_port()?, vm_store::random_password(8)?);
    machine
        .start(restore.then_some(state.as_path()))
        .map_err(|e| engine(&e))?;
    machine
        .serve_screen(port, &password)
        .map_err(|e| engine(&e))?;
    if restore {
        // The disk moves on from here: the saved state no longer matches it.
        let _ = std::fs::remove_file(&state);
    }
    let screen = format!("vnc://:{password}@127.0.0.1:{port}");
    let result = serve(dir, &machine, tx, &rx, suspendable, screen, ready);
    vm_store::clear_run(dir);
    result
}

fn serve(
    dir: &Path,
    machine: &Arc<Machine>,
    tx: Sender<Msg>,
    rx: &Receiver<Msg>,
    suspendable: bool,
    screen: String,
    ready: impl FnOnce(&RunRecord) -> Result<(), Failure>,
) -> Result<(), Failure> {
    let agent: PathBuf = dir.join(AGENT);
    serve_agent(listen(&agent)?, Arc::clone(machine))?;
    serve_control(listen(&dir.join(CONTROL))?, tx)?;
    let rec = RunRecord {
        pid: i32::try_from(std::process::id()).unwrap_or(i32::MAX),
        screen,
        agent: format!("unix:{}", agent.display()),
        suspendable,
    };
    vm_store::write_run(dir, &rec)?;
    ready(&rec)?;
    wait(dir, machine, rx)
}

fn wait(dir: &Path, machine: &Machine, rx: &Receiver<Msg>) -> Result<(), Failure> {
    let Ok(msg) = rx.recv() else { return Ok(()) };
    let (r, reply) = match msg {
        Msg::Vm(Event::GuestStopped) => return Ok(()),
        Msg::Vm(Event::Failed(why)) => return Err(Failure::new(Code::Engine, why)),
        Msg::Control(Command::Kill, reply) => (machine.stop().map_err(|e| engine(&e)), reply),
        Msg::Control(Command::Suspend, reply) => (
            machine
                .suspend(&dir.join(STATE))
                .and_then(|()| machine.stop())
                .map_err(|e| engine(&e)),
            reply,
        ),
        Msg::Control(Command::Stop, reply) => (shut_down(machine, rx), reply),
    };
    let _ = reply.send(r.clone());
    r
}

/// Asks the guest to shut down and waits for it; pulls the plug after `SHUTDOWN`. The agent is
/// asked first; the power button, which a macOS guest answers with a dialog, only without one.
fn shut_down(machine: &Machine, rx: &Receiver<Msg>) -> Result<(), Failure> {
    if !crate::vz_guest::ask_shutdown(machine) && machine.request_stop().is_err() {
        return machine.stop().map_err(|e| engine(&e));
    }
    loop {
        match rx.recv_timeout(SHUTDOWN) {
            Ok(Msg::Vm(_)) => return Ok(()),
            Ok(Msg::Control(_, reply)) => {
                let _ = reply.send(Err(Failure::new(
                    Code::Engine,
                    "the machine is shutting down",
                )));
            }
            Err(_) => return machine.stop().map_err(|e| engine(&e)),
        }
    }
}

/// Sends a command to the runner holding the bundle in `dir` and waits for its answer.
///
/// # Errors
/// `engine` when no runner answers or it fails the command.
pub fn control(dir: &Path, cmd: Command) -> Result<(), Failure> {
    let path = dir.join(CONTROL);
    let mut s = UnixStream::connect(&path).map_err(|e| {
        Failure::new(
            Code::Engine,
            format!("the machine's runner does not answer: {e}"),
        )
    })?;
    writeln!(s, "{}", cmd.as_str()).map_err(|e| Failure::new(Code::Engine, e.to_string()))?;
    let mut line = String::new();
    BufReader::new(s)
        .read_line(&mut line)
        .map_err(|e| Failure::new(Code::Engine, e.to_string()))?;
    let v: serde_json::Value = serde_json::from_str(&line).map_err(|e| {
        Failure::new(
            Code::Engine,
            format!("the runner said {:?}: {e}", line.trim()),
        )
    })?;
    match v.get("error") {
        None => Ok(()),
        Some(e) => Err(Failure::new(
            Code::Engine,
            e.get("message")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("failed")
                .to_owned(),
        )),
    }
}
