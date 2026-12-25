//! The outputs of a program the agent runs (docs/CONTRACT.md T25, T38), read as they come. They
//! belong to the program only while it lives: one it left in the background holds the same pipes
//! open for as long as it likes. So once the program ended they are read until they are quiet
//! past a short grace, and what comes later is thrown away, the pipe kept open: closing it would
//! end the background program at its next line.

use crate::clock::{left, now};
use nix::errno::Errno;
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use std::io::{PipeReader, PipeWriter, Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

/// How long after the program's end its outputs are still read, for what it started to finish
/// writing.
const GRACE: Duration = Duration::from_millis(500);
/// How much is still read past the grace: more than a pipe holds, so all the program wrote
/// itself is read however slowly it is taken, and a background program that never stops writing
/// holds nothing.
const PIPE: usize = 1024 * 1024;
const CHUNK: usize = 64 * 1024;

/// The end of a program as its outputs' readers learn it: a byte in a pipe, which each sees and
/// none takes.
pub(crate) struct Outputs {
    ended: Arc<PipeReader>,
    end: PipeWriter,
    deadline: Option<Instant>,
}

impl Outputs {
    /// For a program that must answer by `deadline`: the grace ends there too.
    pub(crate) fn new(deadline: Option<Instant>) -> std::io::Result<Self> {
        let (ended, end) = std::io::pipe()?;
        Ok(Self {
            ended: Arc::new(ended),
            end,
            deadline,
        })
    }

    /// Reads `r` on a thread of its own, giving each chunk to `take`; `state` comes back once the
    /// program's output is over, and `take` is called no more.
    pub(crate) fn read<S: Send + 'static>(
        &self,
        mut r: impl Read + AsFd + Send + 'static,
        mut state: S,
        take: fn(&mut S, &[u8]),
    ) -> std::io::Result<Receiver<S>> {
        let (tx, rx) = mpsc::channel();
        let (ended, deadline) = (Arc::clone(&self.ended), self.deadline);
        std::thread::Builder::new()
            .name("twin-output".into())
            .spawn(move || {
                read_own(&mut r, &ended, deadline, |b| take(&mut state, b));
                let _ = tx.send(state);
                let _ = std::io::copy(&mut r, &mut std::io::sink());
            })?;
        Ok(rx)
    }

    /// Says the program ended.
    pub(crate) fn end(mut self) {
        // A write of one byte into an empty pipe whose readers we hold neither waits nor fails.
        let _ = self.end.write_all(&[1]);
    }
}

/// Reads what is the program's own: all until it ended, then until `r` is quiet past the grace.
fn read_own(
    r: &mut (impl Read + AsFd),
    ended: &PipeReader,
    deadline: Option<Instant>,
    mut take: impl FnMut(&[u8]),
) {
    let mut chunk = vec![0u8; CHUNK];
    let mut room = PIPE;
    let mut until: Option<Instant> = None;
    loop {
        if let Some(t) = until {
            let [readable] = wait([r.as_fd()], Some(t));
            if !readable {
                return;
            }
        } else {
            let [_, over] = wait([r.as_fd(), ended.as_fd()], None);
            if over {
                let grace = now() + GRACE;
                until = Some(deadline.map_or(grace, |d| d.min(grace)));
                continue;
            }
        }
        let n = match r.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => n,
        };
        take(chunk.get(..n).unwrap_or_default());
        if until.is_some_and(|t| left(t).is_zero()) {
            room = room.saturating_sub(n);
            if room == 0 {
                return;
            }
        }
    }
}

/// Waits until one of `fds` has bytes or its other end closed, or until `t`; which have.
fn wait<const N: usize>(fds: [BorrowedFd<'_>; N], t: Option<Instant>) -> [bool; N] {
    let mut fds = fds.map(|f| PollFd::new(f, PollFlags::POLLIN));
    loop {
        let timeout = t.map_or(PollTimeout::NONE, |t| {
            PollTimeout::try_from(left(t)).unwrap_or(PollTimeout::MAX)
        });
        if poll(&mut fds, timeout) != Err(Errno::EINTR) {
            return fds.map(|f| f.any().unwrap_or(true));
        }
    }
}

#[cfg(test)]
#[path = "program_output_tests.rs"]
mod tests;
