//! Tests of a recording whose file cannot be written to its end (a full disk).

use super::Out;
use std::io::{self, ErrorKind, Write};

/// A disk with room for `room` writes; the one after them fails, and later ones find room again.
struct Disk {
    room: usize,
    writes: usize,
}

impl Write for Disk {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.writes += 1;
        if self.writes == self.room + 1 {
            return Err(ErrorKind::StorageFull.into());
        }
        Ok(b.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn the_first_failed_write_is_kept_and_nothing_follows_it() {
    let mut out = Out {
        file: Disk { room: 2, writes: 0 },
        bytes: 0,
        failed: None,
    };
    assert!(out.take(b"head"), "the first bytes are news");
    assert!(!out.take(b"more"));
    assert_eq!(out.written(), Ok(8));
    assert!(out.take(b"lost"), "a failure is news");
    assert!(!out.take(b"late"), "no hole is written over");
    assert_eq!(out.file.writes, 3);
    assert!(
        out.written()
            .unwrap_err()
            .message
            .contains("cannot be written")
    );
}

/// The whole pump on this Mac's encoder; elsewhere there is none.
#[cfg(target_os = "macos")]
#[test]
fn a_recording_ends_with_the_write_that_failed() {
    use crate::{bench_screen, clock, screen::Session};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    let screen = bench_screen::start(64, 48).unwrap();
    let session =
        Session::connect(&twin_core::url::ScreenUrl::parse(&screen.url).unwrap()).unwrap();
    let stopped = Arc::new(AtomicBool::new(false));
    // A recording that does not notice is stopped as a person would, and its answer is wrong.
    let (flag, waker) = (Arc::clone(&stopped), session.waker());
    crate::emulator_boot::go("test-stop", move || {
        clock::sleep_until(clock::now() + Duration::from_secs(8));
        flag.store(true, Ordering::SeqCst);
        waker.wake();
    });
    let disk = Disk { room: 1, writes: 0 };
    let mut ready = || {};
    let made = super::record(
        &session,
        30,
        twin_vz::Codec::H264,
        disk,
        &stopped,
        &mut ready,
    );
    let failure = made.err().expect("the recording fails");
    assert!(
        failure.message.contains("cannot be written"),
        "{}",
        failure.message
    );
    assert!(!stopped.load(Ordering::SeqCst), "at once, not at the stop");
}
