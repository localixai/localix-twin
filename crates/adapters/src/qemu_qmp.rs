//! The runner's QMP client (docs/CONTRACT.md T62, T63): the core's `qmp_wire` over QEMU's monitor
//! socket. One thread reads what QEMU sends, hands each answer to the call waiting on its id and
//! each event to the runner; a call writes its command and waits on its answer, with a deadline.

use crate::vz_runner::spawn;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_core::qmp_wire::{Command, EventName, Message, Reader, hmp_outcome};

type Waiting = Arc<Mutex<BTreeMap<u64, Sender<Result<Value, Failure>>>>>;

/// A connection to QEMU's monitor.
pub struct Qmp {
    out: Mutex<(UnixStream, u64)>,
    waiting: Waiting,
}

fn engine(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {e}"))
}

impl Qmp {
    /// Takes the monitor's socket and leaves the greeting's negotiation; QEMU's events go to
    /// `events` until the socket closes.
    ///
    /// # Errors
    /// `engine` when the socket fails or QEMU refuses the negotiation.
    pub fn open(stream: UnixStream, events: Sender<EventName>) -> Result<Self, Failure> {
        let mut read = stream.try_clone().map_err(|e| engine("QMP", e))?;
        let waiting: Waiting = Arc::default();
        let held = Arc::clone(&waiting);
        spawn("twin-qmp", move || {
            let mut reader = Reader::default();
            let mut chunk = vec![0u8; 64 * 1024];
            while let Ok(n) = read.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                reader.push(chunk.get(..n).unwrap_or_default());
                for m in reader.by_ref() {
                    deliver(&held, &events, m);
                }
            }
            // Calls still waiting hear that QEMU is gone: their senders drop.
            if let Ok(mut w) = held.lock() {
                w.clear();
            }
        })?;
        let qmp = Self {
            out: Mutex::new((stream, 0)),
            waiting,
        };
        qmp.call(&Command::Capabilities, Duration::from_secs(10))?;
        Ok(qmp)
    }

    /// Sends `cmd` and waits up to `within` for its answer; a monitor command's printed error is
    /// a failure too.
    ///
    /// # Errors
    /// `engine` carrying QEMU's words, or when QEMU closed or did not answer in time.
    pub fn call(&self, cmd: &Command, within: Duration) -> Result<Value, Failure> {
        let (tx, rx) = channel();
        {
            let mut out = self.out.lock().map_err(|e| engine("QMP", e))?;
            out.1 += 1;
            let id = out.1;
            self.waiting
                .lock()
                .map_err(|e| engine("QMP", e))?
                .insert(id, tx);
            out.0
                .write_all(cmd.encode(id).as_bytes())
                .map_err(|e| engine("QMP", e))?;
        }
        let v = rx
            .recv_timeout(within)
            .map_err(|e| engine("QEMU did not answer", e))??;
        if matches!(cmd, Command::SaveVm(_) | Command::LoadVm(_)) {
            hmp_outcome(v.as_str().unwrap_or_default())?;
        }
        Ok(v)
    }
}

fn deliver(waiting: &Waiting, events: &Sender<EventName>, m: Result<Message, Failure>) {
    let answer = |id: Option<u64>, r: Result<Value, Failure>| {
        let tx = id.and_then(|id| waiting.lock().ok()?.remove(&id));
        if let Some(tx) = tx {
            let _ = tx.send(r);
        }
    };
    match m {
        Ok(Message::Return { id, value }) => answer(id, Ok(value)),
        Ok(Message::Error { id, class, desc }) => {
            answer(
                id,
                Err(Failure::new(Code::Engine, format!("QEMU: {class}: {desc}"))),
            );
        }
        Ok(Message::Event { name, .. }) => {
            let _ = events.send(name);
        }
        // The greeting and a line QEMU garbled carry nothing a call waits on.
        Ok(Message::Greeting { .. }) | Err(_) => {}
    }
}
