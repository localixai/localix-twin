//! Tests that a reader who leaves is noticed while nothing is written.

use super::reader_gone;
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::time::Duration;

#[test]
fn a_reader_who_leaves_is_heard_and_a_file_has_none() {
    let (ours, theirs) = UnixStream::pair().unwrap();
    let leaves = std::thread::Builder::new()
        .spawn(move || {
            crate::clock::sleep_until(crate::clock::now() + Duration::from_millis(100));
            drop(theirs);
        })
        .unwrap();
    assert!(reader_gone(&ours));
    leaves.join().unwrap();
    // A pipe, as a program that shows the state gives one.
    let mut child = Command::new("/usr/bin/true")
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    assert!(reader_gone(&child.stdin.take().unwrap()));
    child.wait().unwrap();
    assert!(!reader_gone(&std::fs::File::open("/dev/null").unwrap()));
}
