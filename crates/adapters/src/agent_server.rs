//! The agent, `twin guest serve` (docs/CONTRACT.md T21, T24-T26, T64): it listens on TCP, a unix
//! socket or vsock, admits a connection through its gate (`agent_gate`), reads newline-delimited
//! JSON requests, runs each on a thread of its own (so a slow program never holds the
//! connection's other requests) and writes the answers, matched by id. On Windows it listens on
//! TCP alone.

use crate::agent_gate::{Admit, Gate};
use crate::agent_shell::{self, Sh};
use crate::program::{Program, run};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
#[cfg(unix)]
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use twin_core::agent_wire::{Op, Request, answer, error_answer, exec_answer};
use twin_core::code::{Code, Failure};
use twin_core::url::AgentUrl;

/// The host's context id, as a guest addresses it over vsock.
#[cfg(unix)]
const VMADDR_CID_HOST: u32 = 2;

/// A bound agent, ready to serve.
pub enum Agent {
    /// On TCP.
    Tcp(TcpListener),
    /// On a unix socket.
    #[cfg(unix)]
    Unix(UnixListener),
    /// On a vsock port, inside a VM: the host reaches it through its runner.
    #[cfg(unix)]
    Vsock(twin_vz::vsock::Listener),
}

fn bind_err(what: &str, e: &std::io::Error) -> Failure {
    Failure::new(Code::Engine, format!("cannot listen on {what}: {e}"))
}

impl Agent {
    /// Binds the address; `tcp://host:0` picks a port.
    ///
    /// # Errors
    /// `usage` for a bad URL, `unsupported` for vsock on this machine, `engine` when binding fails.
    pub fn bind(listen: &str) -> Result<Self, Failure> {
        match AgentUrl::parse(listen)? {
            AgentUrl::Tcp { host, port, .. } => TcpListener::bind((host.as_str(), port))
                .map(Self::Tcp)
                .map_err(|e| bind_err(listen, &e)),
            #[cfg(unix)]
            AgentUrl::Unix { path } => {
                let _ = std::fs::remove_file(&path);
                UnixListener::bind(&path)
                    .map(Self::Unix)
                    .map_err(|e| bind_err(listen, &e))
            }
            #[cfg(unix)]
            AgentUrl::Vsock { port } => {
                let l = twin_vz::vsock::Listener::bind(port).map_err(|e| bind_err(listen, &e))?;
                // Inside a VM: tell the host the guest is up, once. A host that does not listen
                // (another tool's VM) refuses, and that changes nothing here.
                let _ = twin_vz::vsock::connect(VMADDR_CID_HOST, crate::vz_ready::READY_PORT);
                Ok(Self::Vsock(l))
            }
            #[cfg(not(unix))]
            AgentUrl::Unix { .. } | AgentUrl::Vsock { .. } => Err(Failure::new(
                Code::Unsupported,
                "on Windows the agent listens on tcp://host:port alone",
            )),
        }
    }

    /// The URL it answers at.
    #[must_use]
    pub fn url(&self) -> String {
        match self {
            Self::Tcp(l) => l
                .local_addr()
                .map(|a| format!("tcp://{a}"))
                .unwrap_or_default(),
            #[cfg(unix)]
            Self::Unix(l) => l
                .local_addr()
                .ok()
                .and_then(|a| a.as_pathname().map(|p| format!("unix:{}", p.display())))
                .unwrap_or_default(),
            #[cfg(unix)]
            Self::Vsock(l) => format!("vsock:{}", l.port()),
        }
    }

    /// Serves connections through `gate` until the process ends; `home` is where a shell
    /// command starts when it names no directory.
    pub fn serve(self, home: Option<PathBuf>, gate: &Arc<Gate>) {
        let spawn = |r, w| spawn_connection(r, w, home.clone(), Arc::clone(gate));
        match self {
            Self::Tcp(l) => {
                for s in l.incoming().flatten() {
                    if let Ok(w) = s.try_clone() {
                        spawn(Box::new(s), Box::new(w));
                    }
                }
            }
            #[cfg(unix)]
            Self::Unix(l) => {
                for s in l.incoming().flatten() {
                    if let Ok(w) = s.try_clone() {
                        spawn(Box::new(s), Box::new(w));
                    }
                }
            }
            #[cfg(unix)]
            Self::Vsock(l) => {
                while let Ok(s) = l.accept() {
                    if let Ok(w) = s.try_clone() {
                        spawn(Box::new(s), Box::new(w));
                    }
                }
            }
        }
    }
}

type Reader = Box<dyn Read + Send>;
type Sink = Box<dyn Write + Send>;

fn spawn_connection(r: Reader, w: Sink, home: Option<PathBuf>, gate: Arc<Gate>) {
    let _ = std::thread::Builder::new()
        .name("twin-agent-conn".into())
        .spawn(move || connection(r, w, home.as_deref(), &gate));
}

fn connection(r: Reader, w: Sink, home: Option<&std::path::Path>, gate: &Gate) {
    let writer: Arc<Mutex<dyn Write + Send>> = Arc::new(Mutex::new(w));
    let mut lines = BufReader::new(r).lines();
    let Some(Ok(first)) = lines.next() else {
        return;
    };
    let first = match gate.admit(&first) {
        Admit::Request => Some(first),
        Admit::Hello => None,
        // Closed unanswered: whoever it is learns nothing.
        Admit::Refused => return,
    };
    let mut lines = first.into_iter().map(Ok).chain(lines);
    while let Some(line) = lines.next() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        // `record` takes the connection: it streams the video until stopped or hung up.
        if let Ok(Request {
            id,
            op: Op::Record(r),
        }) = Request::parse(&line)
        {
            crate::agent_record::serve(&id, r, lines, &writer);
            return;
        }
        // `sh` takes the connection: the lines after it are its standard input.
        if let Ok(Request {
            id,
            op:
                Op::Sh {
                    command,
                    cwd,
                    env,
                    sudo,
                    timeout_ms,
                },
        }) = Request::parse(&line)
        {
            let sh = Sh {
                command: &command,
                cwd: cwd.as_deref(),
                env: &env,
                sudo,
                timeout_ms,
            };
            agent_shell::serve(&id, &sh, home, &mut lines, &writer);
            return;
        }
        let writer = Arc::clone(&writer);
        let _ = std::thread::Builder::new()
            .name("twin-agent-req".into())
            .spawn(move || {
                let reply = respond(&line);
                let mut w = writer.lock().unwrap_or_else(PoisonError::into_inner);
                let _ = writeln!(w, "{reply}").and_then(|()| w.flush());
            });
    }
}

/// The answer to one request line.
#[must_use]
pub fn respond(line: &str) -> Value {
    match Request::parse(line) {
        Err((id, f)) => error_answer(&id, &f),
        Ok(req) => {
            perform(&req.op).map_or_else(|f| error_answer(&req.id, &f), |v| answer(&req.id, v))
        }
    }
}

fn perform(op: &Op) -> Result<Value, Failure> {
    match op {
        Op::Ping => Ok(json!({
            "os": crate::proc_tree::os().as_str(),
            "arch": std::env::consts::ARCH,
            "version": env!("CARGO_PKG_VERSION"),
            "protocol": twin_core::agent_wire::PROTOCOL,
        })),
        Op::Exec {
            argv,
            cwd,
            env,
            stdin,
            timeout_ms,
        } => {
            let r = run(&Program {
                argv,
                cwd: cwd.as_deref(),
                env,
                stdin: stdin.as_deref(),
                timeout_ms: *timeout_ms,
            })?;
            let Value::Object(mut fields) = exec_answer(&Value::Null, &r) else {
                return Ok(Value::Null);
            };
            fields.remove("id");
            Ok(Value::Object(fields))
        }
        Op::Put { path, data } => {
            let bytes = STANDARD
                .decode(data)
                .map_err(|e| Failure::usage(format!("put data is not base64: {e}")))?;
            if let Some(dir) = std::path::Path::new(path).parent() {
                std::fs::create_dir_all(dir).map_err(|e| guest(path, &e))?;
            }
            std::fs::write(path, bytes).map_err(|e| guest(path, &e))?;
            Ok(json!({ "ok": true }))
        }
        Op::Permissions => permissions(),
        Op::Ready { timeout_ms } => crate::guest_ready::wait(*timeout_ms),
        Op::Sh { .. } => Err(Failure::usage(
            "sh takes a connection of its own: send it first on a new one",
        )),
        Op::Record(_) => Err(Failure::usage(
            "record takes a connection of its own: send it first on a new one",
        )),
        Op::RecordStop => crate::agent_record::stop(),
        Op::Get { path } => {
            let bytes = std::fs::read(path).map_err(|e| guest(path, &e))?;
            Ok(json!({ "data": STANDARD.encode(bytes) }))
        }
    }
}

#[cfg(unix)]
fn permissions() -> Result<Value, Failure> {
    crate::access::local().map(|p| p.to_json())
}

#[cfg(not(unix))]
fn permissions() -> Result<Value, Failure> {
    Err(Failure::new(
        Code::Unsupported,
        "permissions are not asked on Windows yet",
    ))
}

fn guest(path: &str, e: &std::io::Error) -> Failure {
    Failure::new(Code::Guest, format!("{path}: {e}"))
}
