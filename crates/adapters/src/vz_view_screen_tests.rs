//! Tests of a viewer's pictures from a VNC screen, on the bench's own.

use super::Seen;
use crate::bench_screen;
use crate::view_device::Changed;
use std::sync::Arc;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;
use twin_core::url::ScreenUrl;

#[test]
fn a_whole_frame_is_told_and_is_a_picture_of_the_screens_size() {
    let screen = bench_screen::start(320, 200).unwrap();
    let (tx, changed) = channel();
    let url = ScreenUrl::parse(&screen.url).unwrap();
    let told: Changed = Arc::new(move |at| {
        let _ = tx.send(at);
    });
    let mut seen = Seen::open(&url, &told).unwrap();
    drop(told);
    let at = changed.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(at > 0.0);
    let picture = seen.picture().unwrap().unwrap();
    assert_eq!(picture.size(), (320, 200));
    drop(seen);
    // Its thread ends with it, and the way it told of changes too.
    let ended = loop {
        if let Err(e) = changed.recv_timeout(Duration::from_secs(10)) {
            break e;
        }
    };
    assert_eq!(ended, RecvTimeoutError::Disconnected);
}
