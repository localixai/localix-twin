//! Tests of who runs a machine: the lock says it, and a process number alone never does.

use super::{RunLock, begin, is_held, to_kill, to_stop};
use crate::vm_store::{RUN_JSON, clear_run, running, write_run};
use crate::vz_runner::spawn;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::channel;
use std::time::Duration;
use twin_core::bundle::RunRecord;

/// The machine's folder of a twin called `box`, gone with the value.
struct Twin(PathBuf);

impl Twin {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("twin-lock-{name}-{}", std::process::id()));
        std::fs::create_dir_all(root.join("box/vm")).unwrap();
        Self(root)
    }
    fn vm(&self) -> PathBuf {
        self.0.join("box/vm")
    }
}

impl Drop for Twin {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn record(pid: u32) -> RunRecord {
    RunRecord {
        pid: i32::try_from(pid).unwrap(),
        screen: "vnc://127.0.0.1:1".into(),
        agent: String::new(),
        suspendable: false,
    }
}

/// A process that lives until it is killed, `args` on its command line.
fn process(args: &[&str]) -> Child {
    Command::new("/bin/sh")
        .args(["-c", "read line; exit"])
        .args(args)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap()
}

fn end(mut child: Child) {
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn another_program_with_a_dead_runners_number_runs_nothing() {
    let t = Twin::new("foreign");
    let other = process(&["editor", "box"]);
    write_run(&t.vm(), &record(other.id())).unwrap();
    assert_eq!(running(&t.vm()), None);
    assert_eq!(to_stop(&t.vm()), None, "down has nothing to stop");
    assert_eq!(to_kill(&t.vm()).unwrap(), None, "nor has rm");
    let hold = RunLock::take(&t.vm()).unwrap();
    assert!(!t.vm().join(RUN_JSON).exists(), "the old record is gone");
    drop(hold);
    end(other);
}

#[test]
fn a_runner_of_an_older_twin_still_counts() {
    let t = Twin::new("older");
    let runner = process(&["twin", "run", "box", "--json"]);
    write_run(&t.vm(), &record(runner.id())).unwrap();
    assert!(running(&t.vm()).is_some());
    assert!(RunLock::take(&t.vm()).is_err(), "a second one is refused");
    assert!(running(&t.vm()).is_some(), "and leaves its record");
    end(runner);
}

#[test]
fn one_runner_holds_a_machine_and_its_record_goes_with_it() {
    let t = Twin::new("one");
    let mut hold = RunLock::take(&t.vm()).unwrap();
    assert!(is_held(&t.vm()));
    assert_eq!(running(&t.vm()), None, "it starts");
    write_run(&t.vm(), &record(1)).unwrap();
    hold.started();
    assert_eq!(running(&t.vm()), Some(record(1)));
    let second = RunLock::take(&t.vm()).unwrap_err();
    assert!(second.message.contains("already running"));
    assert_eq!(running(&t.vm()), Some(record(1)));
    assert!(begin(&t.vm()).unwrap().is_none(), "up has nothing to start");
    drop(hold);
    assert!(!is_held(&t.vm()) && running(&t.vm()).is_none());
    assert!(!t.vm().join(RUN_JSON).exists());
}

#[test]
fn up_and_down_wait_for_a_start_in_progress() {
    let t = Twin::new("start");
    let mut hold = RunLock::take(&t.vm()).unwrap();
    let (tx, rx) = channel();
    for up in [true, false] {
        let (tx, vm) = (tx.clone(), t.vm());
        spawn("asks", move || {
            let runs = if up {
                begin(&vm).unwrap().is_none()
            } else {
                to_stop(&vm).is_some()
            };
            let _ = tx.send(runs);
        })
        .unwrap();
    }
    let early = rx.recv_timeout(Duration::from_millis(200));
    assert!(early.is_err(), "neither answers while it starts");
    write_run(&t.vm(), &record(1)).unwrap();
    hold.started();
    for _ in 0..2 {
        assert!(rx.recv_timeout(Duration::from_secs(10)).unwrap());
    }
}

#[test]
fn a_forced_stop_ends_an_up_that_has_no_runner_yet() {
    let t = Twin::new("prepares");
    let preparing = begin(&t.vm()).unwrap();
    assert!(preparing.is_some());
    let (tx, rx) = channel();
    let vm = t.vm();
    spawn("kills", move || {
        let _ = tx.send(to_kill(&vm));
    })
    .unwrap();
    let early = rx.recv_timeout(Duration::from_millis(200));
    assert!(early.is_err(), "the disk is still in use");
    let refused = RunLock::take(&t.vm()).unwrap_err();
    assert!(refused.message.contains("--force"), "{}", refused.message);
    assert!(!is_held(&t.vm()), "the refused runner holds nothing");
    drop(preparing);
    let stopped = rx.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(stopped.unwrap(), None);
    assert!(
        begin(&t.vm()).unwrap().is_some(),
        "a later up starts afresh"
    );
    drop(RunLock::take(&t.vm()).unwrap());
}

#[test]
fn a_forced_stop_of_a_twin_whose_machine_is_gone_has_nothing_to_end() {
    let t = Twin::new("gone");
    std::fs::remove_dir_all(t.vm()).unwrap();
    assert_eq!(to_kill(&t.vm()).unwrap(), None);
}

#[test]
fn a_start_that_fails_leaves_the_machine_free() {
    let t = Twin::new("fails");
    let hold = RunLock::take(&t.vm()).unwrap();
    let (tx, rx) = channel();
    let vm = t.vm();
    spawn("asks", move || {
        let _ = tx.send(begin(&vm).unwrap().is_some());
    })
    .unwrap();
    drop(hold);
    assert!(rx.recv_timeout(Duration::from_secs(10)).unwrap());
}

#[test]
fn a_runner_on_its_way_out_is_waited_for() {
    let t = Twin::new("leaving");
    let mut leaving = RunLock::take(&t.vm()).unwrap();
    leaving.started();
    clear_run(&t.vm());
    let (tx, rx) = channel();
    let vm = t.vm();
    spawn("next", move || {
        let _ = tx.send(RunLock::take(&vm).map(drop));
    })
    .unwrap();
    assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
    drop(leaving);
    rx.recv_timeout(Duration::from_secs(10)).unwrap().unwrap();
}
