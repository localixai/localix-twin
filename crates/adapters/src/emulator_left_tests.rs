//! Tests of which process a note names: the one that was noted, once its runner is gone, and never
//! another.

use super::{NOTE, end, find, look, note, runs};
use nix::sys::signal::Signal;
use nix::unistd::Pid;
use std::path::PathBuf;
use std::process::{Child, Command};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("twin-left-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn sleeper() -> (Child, Pid) {
    let child = Command::new("sleep").arg("30").spawn().unwrap();
    let pid = Pid::from_raw(i32::try_from(child.id()).unwrap());
    (child, pid)
}

#[test]
fn an_emulator_is_left_only_once_its_runner_is_gone() {
    let vm = folder("runner");
    let (mut child, pid) = sleeper();
    note(&vm, child.id()).unwrap();
    assert_eq!(find(&vm).unwrap(), None, "its runner lives");
    assert!(runs(&vm).unwrap(), "it holds the device all the same");
    end(&vm, Signal::SIGTERM).unwrap();
    assert!(child.try_wait().unwrap().is_none(), "its runner's to end");
    assert!(runs(&vm).unwrap(), "the note stays, should that runner die");
    // The same process as noted by a runner that is no longer its parent.
    let start = look(pid).unwrap().unwrap().1;
    std::fs::write(vm.join(NOTE), format!("{pid} 1 {start}\n")).unwrap();
    assert_eq!(find(&vm).unwrap(), Some(pid));
    assert!(runs(&vm).unwrap());
    end(&vm, Signal::SIGTERM).unwrap();
    assert!(!child.wait().unwrap().success(), "it was ended");
    assert!(!vm.join(NOTE).exists());
    assert!(!runs(&vm).unwrap());
    std::fs::remove_dir_all(vm).unwrap();
}

#[test]
fn a_process_that_got_the_same_number_is_left_alone() {
    let vm = folder("other");
    let (mut child, pid) = sleeper();
    std::fs::write(vm.join(NOTE), format!("{pid} 1 Thu Jan  1 00:00:00 2026\n")).unwrap();
    assert_eq!(find(&vm).unwrap(), None);
    assert!(!runs(&vm).unwrap());
    end(&vm, Signal::SIGKILL).unwrap();
    assert!(child.try_wait().unwrap().is_none(), "it runs on");
    child.kill().unwrap();
    child.wait().unwrap();
    std::fs::remove_dir_all(vm).unwrap();
}
