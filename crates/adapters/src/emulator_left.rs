//! An emulator whose runner died (docs/CONTRACT.md T60): it goes on without one, holding the
//! device and its memory, and nothing speaks to it. The runner notes its emulator beside the run's
//! record as soon as it is spawned, with the time it started, so `up`, `down` and `rm` can end that
//! very process later and never another that got its number.

use nix::sys::signal::Signal;
use nix::unistd::Pid;
use std::fs;
use std::path::Path;
use std::process::Command;
use twin_core::code::{Code, Failure};

/// The note, in the twin's folder: the emulator's process, its runner's, when it started.
const NOTE: &str = "emulator.pid";
/// How long the emulator may take to exit once asked, and then once killed.
#[cfg(target_os = "macos")]
const EXIT: std::time::Duration = std::time::Duration::from_secs(20);

/// Process `pid`'s parent and start time, as `ps` says them in one zone and language; none when
/// there is no such process.
///
/// # Errors
/// `engine` when `ps` cannot be run: whether the process lives is not known then.
fn look(pid: Pid) -> Result<Option<(i32, String)>, Failure> {
    let out = Command::new("/bin/ps")
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .args(["-o", "ppid=,lstart=", "-p", &pid.to_string()])
        .output()
        .map_err(|e| Failure::new(Code::Engine, format!("cannot look at process {pid}: {e}")))?;
    let said = String::from_utf8_lossy(&out.stdout);
    Ok(said
        .trim()
        .split_once(char::is_whitespace)
        .and_then(|(parent, start)| Some((parent.parse().ok()?, start.trim().to_owned()))))
}

/// Notes the emulator `pid` this runner has just spawned for the device in `vm`.
///
/// # Errors
/// `engine` when it has exited already or the note cannot be written.
pub fn note(vm: &Path, pid: u32) -> Result<(), Failure> {
    let failed = |why: String| Failure::new(Code::Engine, format!("the emulator's note: {why}"));
    let raw = i32::try_from(pid).map_err(|e| failed(e.to_string()))?;
    let (runner, start) =
        look(Pid::from_raw(raw))?.ok_or_else(|| failed(format!("no process {pid}")))?;
    fs::write(vm.join(NOTE), format!("{pid} {runner} {start}\n")).map_err(|e| failed(e.to_string()))
}

/// Forgets the note: the emulator has exited.
pub fn forget(vm: &Path) {
    let _ = fs::remove_file(vm.join(NOTE));
}

/// What the note in `vm` says: the emulator's process, its runner's, when it started.
fn read(vm: &Path) -> Option<(Pid, i32, String)> {
    let note = fs::read_to_string(vm.join(NOTE)).ok()?;
    let mut parts = note.trim().splitn(3, ' ');
    let pid = Pid::from_raw(parts.next()?.parse().ok()?);
    let runner = parts.next()?.parse().ok()?;
    Some((pid, runner, parts.next()?.to_owned()))
}

/// The noted emulator of the device in `vm` while it is still the same process, and whether its
/// runner is gone (no longer its parent).
fn noted(vm: &Path) -> Result<Option<(Pid, bool)>, Failure> {
    let Some((pid, runner, start)) = read(vm) else {
        return Ok(None);
    };
    Ok(look(pid)?
        .filter(|(_, now)| *now == start)
        .map(|(parent, _)| (pid, parent != runner)))
}

/// Whether an emulator runs on the device in `vm`, whoever its runner is: from its start on, so
/// while it still boots and has no run's record too.
///
/// # Errors
/// `engine` when the noted process cannot be looked at.
pub fn runs(vm: &Path) -> Result<bool, Failure> {
    Ok(noted(vm)?.is_some())
}

/// The emulator left on the device in `vm`: the noted process, its runner gone. One whose runner
/// lives (it boots, say) is that runner's.
///
/// # Errors
/// As [`runs`].
pub fn find(vm: &Path) -> Result<Option<Pid>, Failure> {
    Ok(noted(vm)?.and_then(|(pid, left)| left.then_some(pid)))
}

/// Ends the emulator left on the device in `vm`, if there is one: `first` asks, SIGKILL follows
/// when it does not exit in time. Returns once it has exited, so the device is free. The note goes
/// only with its process: nothing else names an emulator whose runner dies.
///
/// # Errors
/// `engine` when it does not exit, or cannot be looked at.
pub fn end(vm: &Path, first: Signal) -> Result<(), Failure> {
    match noted(vm)? {
        Some((_, false)) => return Ok(()),
        Some((pid, true)) if !exits(pid, first)? && !exits(pid, Signal::SIGKILL)? => {
            return Err(Failure::new(
                Code::Engine,
                format!("the device's emulator (process {pid}) does not exit"),
            ));
        }
        Some((_, true)) | None => {}
    }
    forget(vm);
    Ok(())
}

/// Sends `signal` to `pid` and waits for the kernel to say it has exited, at most [`EXIT`]; it is
/// no child of ours, so there is nothing to wait on but that event (LS-EVT-1).
#[cfg(target_os = "macos")]
fn exits(pid: Pid, signal: Signal) -> Result<bool, Failure> {
    use nix::errno::Errno;
    use nix::sys::event::{EvFlags, EventFilter, FilterFlag, KEvent, Kqueue};
    let failed = |e: Errno| Failure::new(Code::Engine, format!("process {pid}: {e}"));
    let watch = KEvent::new(
        usize::try_from(pid.as_raw())
            .map_err(|e| Failure::new(Code::Engine, format!("process {pid}: {e}")))?,
        EventFilter::EVFILT_PROC,
        EvFlags::EV_ADD | EvFlags::EV_ONESHOT,
        FilterFlag::NOTE_EXIT,
        0,
        0,
    );
    let queue = Kqueue::new().map_err(failed)?;
    // Watched before the signal goes, so the exit cannot be missed.
    match queue.kevent(&[watch], &mut [], None) {
        Err(Errno::ESRCH) => return Ok(true),
        other => other.map_err(failed)?,
    };
    match nix::sys::signal::kill(pid, signal) {
        Err(Errno::ESRCH) => return Ok(true),
        other => other.map_err(failed)?,
    }
    let limit = nix::libc::timespec {
        tv_sec: i64::try_from(EXIT.as_secs()).unwrap_or(i64::MAX),
        tv_nsec: 0,
    };
    let mut said = [watch];
    queue
        .kevent(&[], &mut said, Some(limit))
        .map(|n| n > 0)
        .map_err(failed)
}

/// Elsewhere than macOS only the exam's stand-in devices run: the signal is enough.
#[cfg(not(target_os = "macos"))]
fn exits(pid: Pid, signal: Signal) -> Result<bool, Failure> {
    match nix::sys::signal::kill(pid, signal) {
        Ok(()) | Err(nix::errno::Errno::ESRCH) => Ok(true),
        Err(e) => Err(Failure::new(Code::Engine, format!("process {pid}: {e}"))),
    }
}

#[cfg(test)]
#[path = "emulator_left_tests.rs"]
mod tests;
