//! What a `vz` runner does while its machine runs (docs/CONTRACT.md T12): it waits for the guest to
//! stop, the machine to fail, or a command from the control socket, and ends the machine or keeps
//! it. The machine is a trait here, so the loop is tested without one.

use crate::clock::{left, now};
use crate::run_lock::RunLock;
use crate::vm_store::STATE;
use crate::vz_control::{Command, Reply};
use std::path::Path;
use std::sync::mpsc::Receiver;
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_vz::{Event, Machine};

/// How long a guest has to shut down when asked before the plug is pulled.
const SHUTDOWN: Duration = Duration::from_secs(90);

/// What the loop hears.
pub(crate) enum Msg {
    Vm(Event),
    Control(Command, Reply),
}

/// What the loop asks of the machine it holds.
pub(crate) trait Held {
    /// Asks the guest to shut down; false when it cannot be asked.
    fn ask_shutdown(&self) -> bool;
    /// Pauses the machine and saves its state to `to`.
    fn suspend(&self, to: &Path) -> Result<(), Failure>;
    /// Runs a paused machine on.
    fn resume(&self) -> Result<(), Failure>;
    /// Pulls the plug.
    fn stop(&self) -> Result<(), Failure>;
}

fn engine(e: &twin_vz::VzError) -> Failure {
    Failure::new(Code::Engine, e.to_string())
}

impl Held for Machine {
    /// The agent is asked first; the power button, which a macOS guest answers with a dialog, only
    /// without one.
    fn ask_shutdown(&self) -> bool {
        crate::vz_guest::ask_shutdown(self) || self.request_stop().is_ok()
    }

    fn suspend(&self, to: &Path) -> Result<(), Failure> {
        Self::suspend(self, to).map_err(|e| engine(&e))
    }

    fn resume(&self) -> Result<(), Failure> {
        Self::resume(self).map_err(|e| engine(&e))
    }

    fn stop(&self) -> Result<(), Failure> {
        Self::stop(self).map_err(|e| engine(&e))
    }
}

/// How a run ended, and the callers it is owed to.
pub(crate) struct Ended {
    result: Result<(), Failure>,
    owed: Vec<Reply>,
}

impl Ended {
    /// Lets the machine go, then tells whoever asked for its end, so their next command finds the
    /// twin stopped; how the run ended.
    ///
    /// # Errors
    /// The run's own failure.
    pub(crate) fn tell(self, hold: RunLock) -> Result<(), Failure> {
        drop(hold);
        for reply in self.owed {
            reply.send(self.result.clone());
        }
        self.result
    }
}

/// Waits until the machine of the bundle in `dir` has ended, by itself or by a command. A command
/// that fails to save it leaves it running, and is waited past.
pub(crate) fn wait(dir: &Path, machine: &impl Held, rx: &Receiver<Msg>) -> Ended {
    loop {
        let (result, owed) = match rx.recv() {
            Err(_) => (Ok(()), Vec::new()),
            // Readiness goes to its own mark, never here.
            Ok(Msg::Vm(Event::GuestReady)) => continue,
            Ok(Msg::Vm(Event::GuestStopped)) => (Ok(()), Vec::new()),
            Ok(Msg::Vm(Event::Failed(why))) => (Err(Failure::new(Code::Engine, why)), Vec::new()),
            Ok(Msg::Control(Command::Kill, reply)) => (machine.stop(), vec![reply]),
            Ok(Msg::Control(Command::Suspend, reply)) => match save(dir, machine) {
                Ok(()) => (machine.stop(), vec![reply]),
                Err(e) => {
                    reply.send(Err(e));
                    continue;
                }
            },
            Ok(Msg::Control(Command::Stop, reply)) => shut_down(machine, rx, reply, SHUTDOWN),
        };
        return Ended { result, owed };
    }
}

/// Saves the machine's state beside its disk. When that fails, as on a full disk, the machine runs
/// on and the half-written state goes, so no later start takes it for a whole one.
fn save(dir: &Path, machine: &impl Held) -> Result<(), Failure> {
    let state = dir.join(STATE);
    let Err(e) = machine.suspend(&state) else {
        return Ok(());
    };
    let _ = std::fs::remove_file(&state);
    let after = machine.resume().map_or_else(
        |r| {
            format!(
                "it does not run on either ({}), so only --force stops it",
                r.message
            )
        },
        |()| "the twin runs on".to_owned(),
    );
    Err(Failure::new(e.code, format!("{}; {after}", e.message)))
}

/// Asks the guest to shut down for the caller of `reply` and waits for it; pulls the plug after
/// `within`, or at once for a caller who asks for that meanwhile. How it went, and every caller it
/// is owed to.
fn shut_down(
    machine: &impl Held,
    rx: &Receiver<Msg>,
    reply: Reply,
    within: Duration,
) -> (Result<(), Failure>, Vec<Reply>) {
    let deadline = now() + within;
    let mut owed = vec![reply];
    if !machine.ask_shutdown() {
        return (machine.stop(), owed);
    }
    let r = loop {
        match rx.recv_timeout(left(deadline)) {
            Ok(Msg::Vm(_)) => break Ok(()),
            Ok(Msg::Control(Command::Stop, reply)) => owed.push(reply),
            Ok(Msg::Control(Command::Suspend, reply)) => reply.send(Err(Failure::new(
                Code::Engine,
                "the machine is shutting down",
            ))),
            Ok(Msg::Control(Command::Kill, reply)) => {
                owed.push(reply);
                break machine.stop();
            }
            Err(_) => break machine.stop(),
        }
    };
    (r, owed)
}

#[cfg(test)]
#[path = "vz_loop_tests.rs"]
mod tests;
