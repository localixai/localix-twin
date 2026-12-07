//! Waiting for QEMU's monitor socket as an event (LS-EVT-1): a kqueue on the socket's folder, so
//! the runner wakes when QEMU makes the socket, and on QEMU's process, so it wakes when QEMU exits
//! before ever making it. Nothing is asked again on a timer.

use crate::clock;
use nix::sys::event::{EvFlags, EventFilter, FilterFlag, KEvent, Kqueue};
use nix::sys::time::TimeSpec;
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;
use twin_core::code::{Code, Failure};

/// A socket file made but not yet listening is looked at again this soon: the moment between
/// QEMU's bind and its listen makes no event of its own.
const BETWEEN_BIND_AND_LISTEN: Duration = Duration::from_millis(20);

fn engine(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {e}"))
}

/// Connects to the socket at `path` once the process `pid` has made it, within `within`.
///
/// # Errors
/// `engine` when the process exits first, or the kqueue fails; `timeout` past `within`.
pub fn connect(path: &Path, pid: u32, within: Duration) -> Result<UnixStream, Failure> {
    let deadline = clock::now() + within;
    let folder = path.parent().unwrap_or_else(|| Path::new("."));
    let dir = std::fs::File::open(folder).map_err(|e| engine("cannot watch the folder", e))?;
    let kq = Kqueue::new().map_err(|e| engine("kqueue", e))?;
    let fd = usize::try_from(dir.as_raw_fd()).map_err(|e| engine("the folder's descriptor", e))?;
    let changes = [
        KEvent::new(
            fd,
            EventFilter::EVFILT_VNODE,
            EvFlags::EV_ADD | EvFlags::EV_CLEAR,
            FilterFlag::NOTE_WRITE,
            0,
            0,
        ),
        KEvent::new(
            usize::try_from(pid).map_err(|e| engine("the process's id", e))?,
            EventFilter::EVFILT_PROC,
            EvFlags::EV_ADD,
            FilterFlag::NOTE_EXIT,
            0,
            0,
        ),
    ];
    kq.kevent(
        &changes,
        &mut [],
        Some(*TimeSpec::from(Duration::ZERO).as_ref()),
    )
    .map_err(|e| engine("kqueue", e))?;
    loop {
        match UnixStream::connect(path) {
            Ok(s) => return Ok(s),
            Err(_) if clock::left(deadline).is_zero() => {
                return Err(Failure::new(
                    Code::Timeout,
                    format!("QEMU made no monitor socket within {} s", within.as_secs()),
                ));
            }
            Err(_) => {}
        }
        let wait = if path.exists() {
            BETWEEN_BIND_AND_LISTEN.min(clock::left(deadline))
        } else {
            clock::left(deadline)
        };
        let mut seen = [KEvent::new(
            0,
            EventFilter::EVFILT_VNODE,
            EvFlags::empty(),
            FilterFlag::empty(),
            0,
            0,
        )];
        let n = kq
            .kevent(&[], &mut seen, Some(*TimeSpec::from(wait).as_ref()))
            .map_err(|e| engine("kqueue", e))?;
        if n > 0 && seen[0].filter().ok() == Some(EventFilter::EVFILT_PROC) {
            return Err(Failure::new(Code::Engine, "QEMU exited as it started"));
        }
    }
}
