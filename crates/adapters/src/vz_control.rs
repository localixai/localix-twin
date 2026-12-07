//! A runner's control socket: what `twin down` and `twin up --wait` ask of the process that holds
//! a machine (stop, suspend, kill; wait for the guest), the runner's side and theirs. The `vz` and
//! the `qemu` runners serve the same one, each handing commands to its own loop.

use crate::vm_store::CONTROL;
use crate::vz_ready::{self, Readiness};
use crate::vz_runner::spawn;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use twin_core::code::{Code, Failure};

/// What a control connection asks of the runner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// Ask the guest to shut down; pull the plug if it does not in time.
    Stop,
    /// Save the machine's state, then stop; the next start resumes it.
    Suspend,
    /// Pull the plug.
    Kill,
    /// Save the running machine as the state `ready` its image's clones start from, then end it
    /// (T61); a `qemu` machine's alone.
    SaveReady,
}

impl Command {
    /// The word on the control socket.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Stop => "stop",
            Self::Suspend => "suspend",
            Self::Kill => "kill",
            Self::SaveReady => "save-ready",
        }
    }

    fn parse(word: &str) -> Option<Self> {
        match word.trim() {
            "stop" => Some(Self::Stop),
            "suspend" => Some(Self::Suspend),
            "kill" => Some(Self::Kill),
            "save-ready" => Some(Self::SaveReady),
            _ => None,
        }
    }
}

/// Serves `listener`: waits for the guest on `up`, and hands each command to the runner's loop as
/// `wrap` makes it, answering what the loop replies.
pub(crate) fn serve_control<M: Send + 'static>(
    listener: UnixListener,
    tx: Sender<M>,
    up: Arc<Readiness>,
    wrap: fn(Command, Reply) -> M,
) -> Result<(), Failure> {
    spawn("twin-control", move || {
        for conn in listener.incoming().flatten() {
            let mut line = String::new();
            let Ok(read) = conn.try_clone() else { continue };
            if BufReader::new(read).read_line(&mut line).is_err() {
                continue;
            }
            if line.trim() == "unready" {
                up.unmark();
                let mut c = conn;
                let _ = writeln!(c, "{{\"ok\":true}}");
                continue;
            }
            if let Some(within) = vz_ready::parse(&line) {
                // Its own thread: a wait for the guest holds no other command up.
                let up = Arc::clone(&up);
                let _ = spawn("twin-ready", move || {
                    let ok = up.wait(within);
                    let mut c = conn;
                    let _ = writeln!(c, "{{\"ok\":{ok}}}");
                });
                continue;
            }
            match Command::parse(&line) {
                Some(cmd) => {
                    let _ = tx.send(wrap(cmd, Reply(Some(conn))));
                }
                None => Reply(Some(conn)).send(Err(Failure::usage(format!(
                    "unknown command {:?}: stop, suspend or kill",
                    line.trim()
                )))),
            }
        }
    })
}

/// The answer owed to one control connection. The runner writes it itself before it moves on, so
/// a runner that ends right after a command never leaves its caller unanswered; one dropped
/// unsent (the runner was gone) answers that the machine stopped.
pub(crate) struct Reply(Option<UnixStream>);

impl Reply {
    /// Writes `r` as the answer.
    pub(crate) fn send(mut self, r: Result<(), Failure>) {
        if let Some(c) = self.0.take() {
            answer(c, &r);
        }
    }
}

impl Drop for Reply {
    fn drop(&mut self) {
        if let Some(c) = self.0.take() {
            answer(c, &Ok(()));
        }
    }
}

fn answer(mut c: UnixStream, r: &Result<(), Failure>) {
    let text = match r {
        Ok(()) => "{\"ok\":true}".to_owned(),
        Err(f) => serde_json::json!({ "error": { "code": f.code.as_str(), "message": f.message } })
            .to_string(),
    };
    let _ = writeln!(c, "{text}");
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

#[cfg(test)]
#[path = "vz_control_tests.rs"]
mod tests;
