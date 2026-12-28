//! Waiting for a change in folders (docs/CONTRACT.md T69), as the kernel tells it (LS-EVT-1): what a
//! person does elsewhere, an application put among the others or a licence accepted, is seen the
//! moment it is there, and nothing looks again and again.

#[cfg(target_os = "macos")]
use std::fs::File;
use std::path::PathBuf;
use twin_core::code::{Code, Failure};

fn engine(e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("cannot watch a folder: {e}"))
}

/// The folders being watched. Made before what is waited for is looked at, so a change between the
/// two is not missed.
#[cfg(target_os = "macos")]
pub(crate) struct Watch {
    queue: nix::sys::event::Kqueue,
    /// Open while they are watched.
    _folders: Vec<File>,
}

#[cfg(target_os = "macos")]
impl Watch {
    /// Watches those of `folders` that are there.
    ///
    /// # Errors
    /// `engine` when the kernel does not watch them.
    pub(crate) fn on(folders: &[PathBuf]) -> Result<Self, Failure> {
        use nix::sys::event::{EvFlags, EventFilter, FilterFlag, KEvent, Kqueue};
        use std::os::fd::AsRawFd;
        let open: Vec<File> = folders.iter().filter_map(|f| File::open(f).ok()).collect();
        let queue = Kqueue::new().map_err(engine)?;
        let changes = open
            .iter()
            .map(|f| {
                Ok(KEvent::new(
                    usize::try_from(f.as_raw_fd()).map_err(engine)?,
                    EventFilter::EVFILT_VNODE,
                    EvFlags::EV_ADD | EvFlags::EV_CLEAR,
                    FilterFlag::NOTE_WRITE
                        | FilterFlag::NOTE_DELETE
                        | FilterFlag::NOTE_RENAME
                        | FilterFlag::NOTE_REVOKE,
                    0,
                    0,
                ))
            })
            .collect::<Result<Vec<_>, Failure>>()?;
        queue.kevent(&changes, &mut [], None).map_err(engine)?;
        Ok(Self {
            queue,
            _folders: open,
        })
    }

    /// Returns at the next change in one of them.
    ///
    /// # Errors
    /// `engine` when the kernel stops telling.
    pub(crate) fn wait(&self) -> Result<(), Failure> {
        use nix::errno::Errno;
        use nix::sys::event::{EvFlags, EventFilter, FilterFlag, KEvent};
        let none = KEvent::new(
            0,
            EventFilter::EVFILT_VNODE,
            EvFlags::empty(),
            FilterFlag::empty(),
            0,
            0,
        );
        loop {
            match self.queue.kevent(&[], &mut [none], None) {
                Err(Errno::EINTR) => {}
                other => return other.map(drop).map_err(engine),
            }
        }
    }
}

/// Elsewhere than macOS nothing is set up, so nothing is waited for.
#[cfg(not(target_os = "macos"))]
pub(crate) struct Watch;

#[cfg(not(target_os = "macos"))]
impl Watch {
    pub(crate) fn on(_: &[PathBuf]) -> Result<Self, Failure> {
        Err(engine("this needs macOS"))
    }

    pub(crate) fn wait(&self) -> Result<(), Failure> {
        Err(engine("this needs macOS"))
    }
}

/// Waits until `there` finds what it looks for, looking again at each change in `folders`, which are
/// asked for again each time, as new ones appear.
///
/// # Errors
/// As [`Watch::on`] and [`Watch::wait`].
pub(crate) fn until<T>(
    folders: impl Fn() -> Vec<PathBuf>,
    there: impl Fn() -> Option<T>,
) -> Result<T, Failure> {
    loop {
        let watch = Watch::on(&folders())?;
        if let Some(found) = there() {
            return Ok(found);
        }
        watch.wait()?;
    }
}
