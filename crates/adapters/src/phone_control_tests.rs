//! Tests of when a phone's runner answers: after it has let the twin go, and not when it was only
//! looked at.

use super::{Asked, Once, Requests, control};
use crate::engine::Down;
use crate::run_lock::{RunLock, is_held};
use crate::vm_store::{CONTROL, held};
use crate::vz_runner::spawn;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::Duration;
use twin_core::code::{Code, Failure};

/// A short folder: a unix socket's path has at most about 100 bytes.
fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(format!("/tmp/tw-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn down_is_answered_once_the_twin_is_let_go() {
    let vm = folder("go");
    let hold = RunLock::take(&vm).unwrap();
    let (ended, requests) = (Arc::new(Once::default()), Arc::new(Requests::default()));
    let e = Arc::clone(&ended);
    requests
        .serve(&vm, move |_| {
            e.set();
            Asked::Ended(Ok(()))
        })
        .unwrap();
    let (tx, rx) = channel();
    let dir = vm.clone();
    spawn("down", move || {
        let r = control(&dir, Down::Stop);
        let _ = tx.send((r, is_held(&dir)));
    })
    .unwrap();
    ended.gone();
    let early = rx.recv_timeout(Duration::from_millis(200));
    assert!(early.is_err(), "the device ended, the twin is still held");
    drop(hold);
    requests.let_go();
    let (r, still) = rx.recv_timeout(Duration::from_secs(10)).unwrap();
    r.unwrap();
    assert!(!still, "the next command finds it free");
    std::fs::remove_dir_all(vm).unwrap();
}

#[test]
fn a_look_at_the_socket_asks_for_nothing() {
    let vm = folder("look");
    let requests = Arc::new(Requests::default());
    let (tx, rx) = channel();
    requests
        .serve(&vm, move |how| {
            let _ = tx.send(how);
            Asked::RunsOn(Failure::new(Code::Engine, "no room"))
        })
        .unwrap();
    assert!(held(&vm));
    drop(UnixStream::connect(vm.join(CONTROL)).unwrap());
    let refused = control(&vm, Down::Suspend).unwrap_err();
    assert_eq!(
        refused.message, "no room",
        "answered though the twin runs on"
    );
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), [Down::Suspend]);
    std::fs::remove_dir_all(vm).unwrap();
}
