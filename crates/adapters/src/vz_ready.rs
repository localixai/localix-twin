//! Whether a `vz` twin's guest is up: its agent announces itself on [`READY_PORT`] of the host
//! when it starts, the runner marks it, and `twin up --wait` waits on that mark through the
//! runner's control socket, with a deadline and no polling.

use crate::clock;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use twin_core::code::{Code, Failure};

/// The host's vsock port a guest's agent connects to once when it starts.
pub const READY_PORT: u32 = 7001;

/// Whether the guest has announced itself, and who waits for it.
#[derive(Debug, Default)]
pub struct Readiness {
    up: Mutex<bool>,
    changed: Condvar,
}

impl Readiness {
    /// Not up yet, or up already (a machine resumed from a saved state runs its agent already).
    #[must_use]
    pub fn new(up: bool) -> Arc<Self> {
        Arc::new(Self {
            up: Mutex::new(up),
            changed: Condvar::new(),
        })
    }

    /// The guest announced itself.
    pub fn mark(&self) {
        if let Ok(mut up) = self.up.lock() {
            *up = true;
        }
        self.changed.notify_all();
    }

    /// The guest's agent is about to start again: the next announcement is waited for.
    pub fn unmark(&self) {
        if let Ok(mut up) = self.up.lock() {
            *up = false;
        }
    }

    /// Waits until the guest is up or `within` passes; whether it is up.
    #[must_use]
    pub fn wait(&self, within: Duration) -> bool {
        let deadline = clock::now() + within;
        let Ok(mut up) = self.up.lock() else {
            return false;
        };
        while !*up {
            let left = clock::left(deadline);
            if left.is_zero() {
                return false;
            }
            match self.changed.wait_timeout(up, left) {
                Ok((guard, _)) => up = guard,
                Err(_) => return false,
            }
        }
        true
    }
}

/// The control line that asks the runner to wait for the guest: `ready <ms>`.
#[must_use]
pub fn parse(line: &str) -> Option<Duration> {
    line.trim()
        .strip_prefix("ready ")
        .and_then(|ms| ms.trim().parse::<u64>().ok())
        .map(Duration::from_millis)
}

/// Asks the runner of the bundle in `dir` to answer once the guest is up.
///
/// # Errors
/// `engine` when no runner answers, `timeout` when the guest has not announced itself in time.
pub fn wait(dir: &Path, within: Duration) -> Result<(), Failure> {
    if announced(dir, within)? {
        return Ok(());
    }
    Err(Failure::new(
        Code::Timeout,
        format!(
            "the guest's agent did not announce itself within {} s (an agent older than this \
             twin never does: put this twin in the image as /usr/local/bin/twin)",
            within.as_secs()
        ),
    ))
}

/// Whether the guest of the runner in `dir` announced itself within `within`.
///
/// # Errors
/// `engine` when no runner answers.
pub fn announced(dir: &Path, within: Duration) -> Result<bool, Failure> {
    let mut s = UnixStream::connect(dir.join(crate::vm_store::CONTROL)).map_err(|e| {
        Failure::new(
            Code::Engine,
            format!("the machine's runner does not answer: {e}"),
        )
    })?;
    writeln!(s, "ready {}", within.as_millis())
        .map_err(|e| Failure::new(Code::Engine, e.to_string()))?;
    let mut line = String::new();
    BufReader::new(s)
        .read_line(&mut line)
        .map_err(|e| Failure::new(Code::Engine, e.to_string()))?;
    Ok(line.contains("\"ok\":true"))
}

/// Tells the runner of the bundle in `dir` that the guest's agent is about to start again, so a
/// `wait` after it answers on the new agent's announcement.
///
/// # Errors
/// `engine` when no runner answers, or one too old to know the command.
pub fn unready(dir: &Path) -> Result<(), Failure> {
    let mut s = UnixStream::connect(dir.join(crate::vm_store::CONTROL)).map_err(|e| {
        Failure::new(
            Code::Engine,
            format!("the machine's runner does not answer: {e}"),
        )
    })?;
    writeln!(s, "unready").map_err(|e| Failure::new(Code::Engine, e.to_string()))?;
    let mut line = String::new();
    BufReader::new(s)
        .read_line(&mut line)
        .map_err(|e| Failure::new(Code::Engine, e.to_string()))?;
    if line.contains("\"ok\":true") {
        Ok(())
    } else {
        Err(Failure::new(
            Code::Engine,
            "the machine's runner is older than this twin: stop the twin and start it again",
        ))
    }
}
