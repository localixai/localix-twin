//! What of a program's output is its own, on pipes a test holds the other end of.

use super::{CHUNK, Outputs, PIPE};
use crate::clock::{ms_since, now};
use std::io::Write;
use std::time::Duration;

fn keep(all: &mut Vec<u8>, b: &[u8]) {
    all.extend_from_slice(b);
}

#[test]
fn a_pipe_still_held_is_let_go_after_the_grace_and_stays_open() {
    let (r, mut w) = std::io::pipe().unwrap();
    let outputs = Outputs::new(None).unwrap();
    let read = outputs.read(r, Vec::new(), keep).unwrap();
    w.write_all(b"hi").unwrap();
    let start = now();
    outputs.end();
    assert_eq!(read.recv().unwrap(), b"hi");
    assert!((400..3000).contains(&ms_since(start)));
    // More than the pipe holds: somebody goes on reading it.
    w.write_all(&vec![0; CHUNK * 8]).unwrap();
}

#[test]
fn a_deadline_ends_the_grace() {
    let (r, _w) = std::io::pipe().unwrap();
    let start = now();
    let outputs = Outputs::new(Some(start + Duration::from_millis(50))).unwrap();
    let read = outputs.read(r, Vec::new(), keep).unwrap();
    outputs.end();
    assert!(read.recv().unwrap().is_empty());
    assert!(ms_since(start) < 400);
}

#[test]
fn what_the_program_wrote_is_read_however_slowly_it_is_taken() {
    let (r, mut w) = std::io::pipe().unwrap();
    let outputs = Outputs::new(Some(now())).unwrap();
    let read = outputs
        .read(r, 0, |n: &mut usize, b| {
            // The host is slow to take it, and the deadline has passed.
            let (_tx, rx) = std::sync::mpsc::channel::<()>();
            assert!(rx.recv_timeout(Duration::from_millis(1)).is_err());
            *n += b.len();
        })
        .unwrap();
    w.write_all(&vec![1; CHUNK * 4]).unwrap();
    outputs.end();
    assert_eq!(read.recv().unwrap(), CHUNK * 4);
}

#[test]
fn a_pipe_written_for_ever_is_let_go() {
    let (r, mut w) = std::io::pipe().unwrap();
    let outputs = Outputs::new(Some(now())).unwrap();
    let read = outputs
        .read(r, 0, |n: &mut usize, b| *n += b.len())
        .unwrap();
    outputs.end();
    let writing = std::thread::Builder::new()
        .spawn(move || {
            for _ in 0..64 {
                w.write_all(&vec![0; CHUNK]).unwrap();
            }
        })
        .unwrap();
    assert!(read.recv().unwrap() <= PIPE + CHUNK);
    writing.join().unwrap();
}
