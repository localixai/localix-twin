//! Hearing that whoever reads this program's output has gone (docs/CONTRACT.md T69): a long command
//! that says nothing for a while would otherwise go on for nobody. The kernel tells it (LS-EVT-1).

use std::os::fd::AsRawFd;

/// Returns `true` once nobody reads `out` any more; `false` at once for what no one reads as it
/// comes, a file say, and where the kernel does not tell.
#[cfg(target_os = "macos")]
pub fn reader_gone(out: &impl AsRawFd) -> bool {
    use nix::errno::Errno;
    use nix::sys::event::{EvFlags, EventFilter, FilterFlag, KEvent, Kqueue};
    let (Ok(fd), Ok(queue)) = (usize::try_from(out.as_raw_fd()), Kqueue::new()) else {
        return false;
    };
    let watch = KEvent::new(
        fd,
        EventFilter::EVFILT_WRITE,
        // Told of a change, not of the state: room to write is there nearly always.
        EvFlags::EV_ADD | EvFlags::EV_CLEAR,
        FilterFlag::empty(),
        0,
        0,
    );
    if queue.kevent(&[watch], &mut [], None).is_err() {
        return false;
    }
    let mut said = [watch];
    loop {
        match queue.kevent(&[], &mut said, None) {
            Ok(_) if said.iter().any(|e| e.flags().contains(EvFlags::EV_EOF)) => return true,
            Ok(_) | Err(Errno::EINTR) => {}
            Err(_) => return false,
        }
    }
}

/// Elsewhere than macOS nothing is set up, so nothing runs long enough to ask.
#[cfg(not(target_os = "macos"))]
pub fn reader_gone(_: &impl AsRawFd) -> bool {
    false
}

#[cfg(test)]
#[cfg(target_os = "macos")]
#[path = "hang_up_tests.rs"]
mod tests;
