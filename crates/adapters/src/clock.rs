//! The one place the adapters read the clock: deadlines for sockets and programs, and the times
//! a result reports (LS-CORE-3 keeps the core clock-free).

use std::time::{Duration, Instant};

/// Now.
#[must_use]
pub fn now() -> Instant {
    #[expect(
        clippy::disallowed_methods,
        reason = "the adapters' single clock: deadlines and durations"
    )]
    let t = Instant::now();
    t
}

/// Milliseconds since `start`, as the contract reports them.
#[must_use]
pub fn ms_since(start: Instant) -> u64 {
    u64::try_from(now().saturating_duration_since(start).as_millis()).unwrap_or(u64::MAX)
}

/// Milliseconds since `start` with a fraction, for measurements.
#[must_use]
pub fn ms_f64(start: Instant) -> f64 {
    now().saturating_duration_since(start).as_secs_f64() * 1000.0
}

/// What is left until `deadline`, zero once it passed.
#[must_use]
pub fn left(deadline: Instant) -> Duration {
    deadline.saturating_duration_since(now())
}

/// Returns at `deadline`: input sent on a schedule (a glide, paced typing) waits for its moment.
/// A deadline, not a poll: nothing is checked again and again (LS-EVT-1).
pub fn sleep_until(deadline: Instant) {
    let rest = left(deadline);
    if !rest.is_zero() {
        #[expect(
            clippy::disallowed_methods,
            reason = "pacing input to its schedule: the wait ends at a deadline, it polls nothing"
        )]
        std::thread::sleep(rest);
    }
}

/// Seconds since the Unix epoch, for the times a twin's details report.
#[must_use]
pub fn unix_now() -> u64 {
    #[expect(
        clippy::disallowed_methods,
        reason = "the adapters' single clock: the wall time details report"
    )]
    let t = std::time::SystemTime::now();
    unix(t)
}

/// Milliseconds since the Unix epoch: the time a recording's tape keeps its acts by, so acts sent
/// by different processes line up.
#[must_use]
pub fn unix_ms() -> u64 {
    #[expect(
        clippy::disallowed_methods,
        reason = "the adapters' single clock: the wall time a recording's acts are timed by"
    )]
    let t = std::time::SystemTime::now();
    t.duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// The same with a fraction, for what is measured by it: when a live screen's picture was made.
#[must_use]
pub fn unix_ms_f64() -> f64 {
    #[expect(
        clippy::disallowed_methods,
        reason = "the adapters' single clock: the wall time a picture is made at"
    )]
    let t = std::time::SystemTime::now();
    t.duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

/// A wall time as seconds since the Unix epoch, zero before it.
#[must_use]
pub fn unix(t: std::time::SystemTime) -> u64 {
    t.duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
