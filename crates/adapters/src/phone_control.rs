//! A phone runner's control socket (docs/CONTRACT.md T60, T61): what `twin down` asks of the
//! process that holds an Android or iPhone device, the runner's side and theirs. A request that
//! ends the device is answered only once the runner has let the twin go, so whoever hears that the
//! twin is down can start, clone or remove it at once.

use crate::emulator_boot::go;
use crate::engine::Down;
use crate::vm_store::CONTROL;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;
use twin_core::code::{Code, Failure};

/// How long a connection has to say what it asks.
const ASK: Duration = Duration::from_secs(5);

fn engine(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {e}"))
}

/// Something that happens once, for the ones who wait on it.
#[derive(Default)]
pub struct Once {
    done: Mutex<bool>,
    cv: Condvar,
}

impl Once {
    /// It happened.
    pub fn set(&self) {
        *self.done.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.cv.notify_all();
    }

    /// Waits up to `within`; whether it happened.
    pub fn wait(&self, within: Duration) -> bool {
        let g = self.done.lock().unwrap_or_else(PoisonError::into_inner);
        *self
            .cv
            .wait_timeout_while(g, within, |d| !*d)
            .unwrap_or_else(PoisonError::into_inner)
            .0
    }

    /// Waits until it happened.
    pub fn gone(&self) {
        let g = self.done.lock().unwrap_or_else(PoisonError::into_inner);
        drop(self.cv.wait_while(g, |d| !*d));
    }
}

/// What came of a request.
pub enum Asked {
    /// The device has ended, or is about to, and how that went.
    Ended(Result<(), Failure>),
    /// The request failed and the device runs on.
    RunsOn(Failure),
}

/// The requests of one run.
#[derive(Default)]
pub struct Requests {
    free: Once,
    answering: Mutex<Vec<JoinHandle<()>>>,
}

impl Requests {
    /// Serves the control socket of the device in `vm`: `act` does what each request asks.
    ///
    /// # Errors
    /// `engine` when the socket cannot be made.
    pub fn serve(
        self: &Arc<Self>,
        vm: &Path,
        act: impl Fn(Down) -> Asked + Send + Sync + 'static,
    ) -> Result<(), Failure> {
        let path = vm.join(CONTROL);
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).map_err(|e| engine("no control socket", e))?;
        let (all, act) = (Arc::clone(self), Arc::new(act));
        go("control", move || {
            for conn in listener.incoming().flatten() {
                let (own, act) = (Arc::clone(&all), Arc::clone(&act));
                // A thread that cannot start drops the connection, as one that ended would.
                let started = std::thread::Builder::new()
                    .name("control-answer".into())
                    .spawn(move || own.answer(conn, &*act));
                if let Ok(t) = started {
                    let mut answering =
                        all.answering.lock().unwrap_or_else(PoisonError::into_inner);
                    answering.retain(|t| !t.is_finished());
                    answering.push(t);
                }
            }
        });
        Ok(())
    }

    fn answer(&self, conn: UnixStream, act: &impl Fn(Down) -> Asked) {
        let mut line = String::new();
        let _ = conn.set_read_timeout(Some(ASK));
        let Ok(mut w) = conn.try_clone() else { return };
        if BufReader::new(conn).read_line(&mut line).is_err() {
            return;
        }
        let said = match parse(line.trim()).map(act) {
            Some(Asked::Ended(r)) => {
                self.free.gone();
                r
            }
            Some(Asked::RunsOn(e)) => Err(e),
            // Somebody who only looked whether anyone answers here says nothing.
            None => Err(Failure::usage("a runner is asked to stop, suspend or kill")),
        };
        let reply = said.map_or_else(|e| e.message, |()| "ok".to_owned());
        let _ = writeln!(w, "{reply}");
    }

    /// The runner has let the twin go: whoever asked for that hears it before this returns, so the
    /// process may end.
    pub fn let_go(&self) {
        self.free.set();
        let answering = std::mem::take(
            &mut *self
                .answering
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        );
        for t in answering {
            let _ = t.join();
        }
    }
}

const fn word(how: Down) -> &'static str {
    match how {
        Down::Stop => "stop",
        Down::Suspend => "suspend",
        Down::Kill => "kill",
    }
}

fn parse(said: &str) -> Option<Down> {
    [Down::Stop, Down::Suspend, Down::Kill]
        .into_iter()
        .find(|how| word(*how) == said)
}

/// Asks the runner of the twin in `vm` to stop as `how` says, and waits for it.
///
/// # Errors
/// `engine` when the runner does not answer or the stop failed.
pub fn control(vm: &Path, how: Down) -> Result<(), Failure> {
    let mut s = UnixStream::connect(vm.join(CONTROL))
        .map_err(|e| engine("the twin's runner does not answer", e))?;
    writeln!(s, "{}", word(how)).map_err(|e| engine("the twin's runner does not answer", e))?;
    let mut reply = String::new();
    BufReader::new(s)
        .read_line(&mut reply)
        .map_err(|e| engine("the twin's runner did not answer", e))?;
    match reply.trim() {
        "ok" | "" => Ok(()),
        other => Err(Failure::new(Code::Engine, other.to_owned())),
    }
}

#[cfg(test)]
#[path = "phone_control_tests.rs"]
mod tests;
