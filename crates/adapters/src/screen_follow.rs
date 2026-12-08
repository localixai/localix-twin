//! Following a screen's pictures as they come, for a recorder (T49): the next whole frame after
//! one already taken, and a [`Waker`] another thread uses to end that wait. Waits are on the
//! reader's updates or a deadline, never a poll (LS-EVT-1).

use super::{Session, Shared};
use std::sync::{Arc, PoisonError};
use std::time::Instant;
use twin_core::code::{Code, Failure};
use twin_core::frame::Frame;

/// What [`Session::next_frame`] saw.
#[derive(Debug)]
pub enum Next<T> {
    /// A frame, what was made of it and its update's count.
    Frame(T, u64),
    /// A wake, and the count of wakes so far.
    Woken(u64),
    /// Neither before the deadline.
    Timeout,
}

/// Wakes a recorder waiting on a session's frames.
#[derive(Clone)]
pub struct Waker(Arc<Shared>);

impl Waker {
    /// Wakes every waiter once.
    pub fn wake(&self) {
        let mut st = self.0.state.lock().unwrap_or_else(PoisonError::into_inner);
        st.nudges += 1;
        drop(st);
        self.0.changed.notify_all();
    }
}

impl Session {
    /// Waits for a whole frame drawn after update `after` (0 takes the first) or a wake after
    /// wake `nudges`, until `deadline`. On a frame, runs `f` on it.
    ///
    /// # Errors
    /// The connection's failure.
    pub fn next_frame<T>(
        &self,
        after: u64,
        nudges: u64,
        deadline: Instant,
        f: impl FnOnce(&Frame) -> T,
    ) -> Result<Next<T>, Failure> {
        self.want_frames()?;
        match self.wait_until(deadline, |st| {
            (st.ready && st.drawn > after) || st.nudges > nudges
        }) {
            Ok(st) if st.nudges > nudges => Ok(Next::Woken(st.nudges)),
            Ok(st) => Ok(Next::Frame(f(&st.frame), st.drawn)),
            Err(e) if e.code == Code::Timeout => Ok(Next::Timeout),
            Err(e) => Err(e),
        }
    }

    /// A handle that wakes [`Session::next_frame`] from another thread.
    #[must_use]
    pub fn waker(&self) -> Waker {
        Waker(Arc::clone(&self.shared))
    }
}
