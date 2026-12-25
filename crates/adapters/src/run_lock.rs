//! Who runs a machine of this Mac (docs/CONTRACT.md T12, T60, T61), told by locks the kernel drops
//! with their process, so a runner that dies in any way leaves nothing that reads as running. Four
//! files beside the machine: `run.lock`, held by the runner from its first line to its last, its
//! process inside; `start.lock`, held by the runner until the machine runs; `up.lock`, held by the
//! `twin up` that starts one, from before it prepares the disk; `stop.lock`, held by a forced stop
//! that ends a start, so that start gets no machine. `run.json` is only the endpoints of the one
//! who holds `run.lock`.

use crate::vm_store::{self, RUN_JSON};
use crate::vz_runner::spawn;
use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Seek, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::channel;
use std::time::Duration;
use twin_core::bundle::RunRecord;
use twin_core::code::{Code, Failure};

const RUN: &str = "run.lock";
const START: &str = "start.lock";
const UP: &str = "up.lock";
const STOP: &str = "stop.lock";
/// How long a runner that has let its machine go, or was killed, may take to exit.
const EXIT: Duration = Duration::from_secs(20);

fn io(path: &Path, e: &std::io::Error) -> Failure {
    Failure::new(Code::Engine, format!("{}: {e}", path.display()))
}

/// `dir`'s lock file `name`, made when missing.
pub(crate) fn file(dir: &Path, name: &str) -> Result<File, Failure> {
    let path = dir.join(name);
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&path)
        .map_err(|e| io(&path, &e))
}

/// Waits until nobody holds `dir`'s lock `name` for itself; one never taken is free.
fn wait_free(dir: &Path, name: &str) {
    if let Ok(f) = File::open(dir.join(name)) {
        let _ = f.lock_shared();
    }
}

/// `f` locked for its holder alone, or shared; none when that takes longer than `within`.
fn locked(f: File, shared: bool, within: Duration) -> Result<Option<File>, Failure> {
    let (tx, rx) = channel();
    spawn("twin-lock", move || {
        let r = if shared { f.lock_shared() } else { f.lock() };
        let _ = tx.send(r.map(|()| f));
    })?;
    rx.recv_timeout(within)
        .ok()
        .transpose()
        .map_err(|e| Failure::new(Code::Engine, format!("cannot lock the machine: {e}")))
}

/// A runner's hold on the machine in a folder. Dropped, it forgets the run's record and sockets,
/// and then lets go.
#[derive(Debug)]
pub struct RunLock {
    dir: PathBuf,
    start: Option<File>,
    run: File,
}

impl RunLock {
    /// Takes the machine in `dir` for this process, to start it. Waits for a start in progress.
    ///
    /// # Errors
    /// `engine` when another runner holds it, a forced stop ends this start, or the lock cannot be
    /// had.
    pub fn take(dir: &Path) -> Result<Self, Failure> {
        // Held first: from here on no other runner starts, so what is there now stays true.
        let start = file(dir, START)?;
        start.lock().map_err(|e| io(&dir.join(START), &e))?;
        if vm_store::running(dir).is_some() || (is_held(dir) && dir.join(RUN_JSON).exists()) {
            return Err(Failure::new(Code::Engine, "the machine is already running"));
        }
        // What a dead runner left would read as this one's until it writes its own.
        vm_store::clear_run(dir);
        // Held without a record: a runner about to exit, or somebody looking for an instant.
        let mut run = locked(file(dir, RUN)?, false, EXIT)?.ok_or_else(|| {
            let who = pid(dir).map_or_else(String::new, |p| format!(" (process {p})"));
            Failure::new(
                Code::Engine,
                format!("another runner{who} still holds the machine"),
            )
        })?;
        run.set_len(0)
            .and_then(|()| run.rewind())
            .and_then(|()| writeln!(run, "{}", std::process::id()))
            .map_err(|e| io(&dir.join(RUN), &e))?;
        let hold = Self {
            dir: dir.to_owned(),
            start: Some(start),
            run,
        };
        // Asked with `run.lock` held, and `to_kill` looks for that lock with this one held: one of
        // the two always sees the other.
        not_stopped(dir)?;
        Ok(hold)
    }

    /// The machine runs and its record is written: whoever waited for the start goes on.
    pub fn started(&mut self) {
        self.start = None;
    }
}

impl Drop for RunLock {
    fn drop(&mut self) {
        vm_store::clear_run(&self.dir);
        // Said, not left to the close: a program another thread is starting has a copy of the
        // descriptor for an instant, and would hold the lock with it.
        let _ = self.run.unlock();
    }
}

/// Whether a runner holds the machine in `dir`: from its first line on, so while it starts too.
#[must_use]
pub fn is_held(dir: &Path) -> bool {
    is_locked(dir, RUN)
}

/// Whether somebody holds `dir`'s lock `name` for itself.
fn is_locked(dir: &Path, name: &str) -> bool {
    File::open(dir.join(name))
        .is_ok_and(|f| matches!(f.try_lock_shared(), Err(TryLockError::WouldBlock)))
}

/// Refuses a start while a forced stop ends the starts of the machine in `dir`.
fn not_stopped(dir: &Path) -> Result<(), Failure> {
    if is_locked(dir, STOP) {
        return Err(Failure::new(
            Code::Engine,
            "the start was ended by `twin down --force` or `twin rm`",
        ));
    }
    Ok(())
}

/// The process of the runner that holds the machine in `dir`, as it wrote it.
#[must_use]
pub fn pid(dir: &Path) -> Option<i32> {
    let said = std::fs::read_to_string(dir.join(RUN)).ok()?;
    said.trim().parse().ok().filter(|p| *p > 0)
}

/// Whether process `pid` is a runner of the machine in `dir` that an older `twin` started: it holds
/// no lock, so its command line says it, `twin run <name>`. Another program that got the number of
/// a dead runner is none, nor is a dead runner nobody waited for.
#[must_use]
pub fn is_older_runner(dir: &Path, pid: i32) -> bool {
    let Some(name) = dir.parent().and_then(Path::file_name) else {
        return false;
    };
    let Ok(out) = Command::new("/bin/ps")
        .args(["-ww", "-o", "command=", "-p", &pid.to_string()])
        .output()
    else {
        return false;
    };
    let said = String::from_utf8_lossy(&out.stdout);
    let mut words = said.split_whitespace();
    words.any(|w| w == "run") && words.any(|w| name.to_str() == Some(w))
}

/// Before `twin up` starts the machine in `dir`: a hold that lets one `up` at a time do so, kept
/// until the machine runs; none when it runs already, once a start in progress has ended.
///
/// # Errors
/// `engine` when the lock cannot be had, or a forced stop ends the start this one waited for.
pub fn begin(dir: &Path) -> Result<Option<File>, Failure> {
    let up = file(dir, UP)?;
    up.lock().map_err(|e| io(&dir.join(UP), &e))?;
    not_stopped(dir)?;
    Ok(started(dir).is_none().then_some(up))
}

/// The record of the runner of `dir`, awaited while it starts; none when nothing runs there.
fn started(dir: &Path) -> Option<RunRecord> {
    if let Some(rec) = vm_store::running(dir) {
        return Some(rec);
    }
    if !is_held(dir) {
        return None;
    }
    wait_free(dir, START);
    vm_store::running(dir)
}

/// Before `twin down` stops the machine in `dir`: its runner's record, none when nothing runs. A
/// start in progress is awaited, so a twin never comes up after it was said to be down.
#[must_use]
pub fn to_stop(dir: &Path) -> Option<RunRecord> {
    if vm_store::running(dir).is_none() {
        wait_free(dir, UP);
    }
    started(dir)
}

/// Before `twin down --force` stops the machine in `dir`: as [`to_stop`], but a runner that still
/// starts its machine is killed instead of awaited, and the machine ends with it. An `up` that has
/// no runner yet may have the disk open on this Mac, so it is let finish that and then gets none.
///
/// # Errors
/// `engine` when that runner does not end, or a lock cannot be had.
pub fn to_kill(dir: &Path) -> Result<Option<RunRecord>, Failure> {
    let rec = vm_store::running(dir);
    if rec.is_some() {
        return Ok(rec);
    }
    if !is_held(dir) && !is_locked(dir, UP) {
        // A start that ended between the two looks has its record by now.
        return Ok(vm_store::running(dir));
    }
    let stop = file(dir, STOP)?;
    stop.lock().map_err(|e| io(&dir.join(STOP), &e))?;
    if is_held(dir) {
        if let Some(pid) = pid(dir) {
            // One that has just exited is what was asked for.
            let _ = kill(Pid::from_raw(pid), Signal::SIGKILL);
        }
        if locked(file(dir, RUN)?, true, EXIT)?.is_none() {
            return Err(Failure::new(
                Code::Engine,
                "the runner that starts the machine does not end",
            ));
        }
    }
    wait_free(dir, UP);
    let rec = vm_store::running(dir);
    // Said for the reason `RunLock` says it: the next `up` is not to be refused.
    let _ = stop.unlock();
    Ok(rec)
}

#[cfg(test)]
#[path = "run_lock_tests.rs"]
mod tests;
