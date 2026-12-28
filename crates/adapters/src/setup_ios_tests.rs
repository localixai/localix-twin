//! Tests of the iPhone's steps from nothing to an iOS that runs, on a stand-in Xcode
//! (`xcode_tests`): no App Store, no administrator, no download.

use super::Ios;
use crate::setup::{Asked, Needs, Progress};
use crate::twins::Twins;
use crate::twins_linux::LinuxInstall;
use crate::xcode::tests::{Apps, script};
use serde_json::Value;
use std::fs;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;
use twin_core::code::Failure;

const WITHIN: Duration = Duration::from_secs(20);

fn ios(apps: &Apps) -> Ios {
    let traces = apps.0.join("traces");
    fs::create_dir_all(&traces).unwrap();
    Ios {
        xcode: apps.xcode(),
        traces: vec![traces],
    }
}

/// Runs the steps on a thread of their own; each state as it is said, then how it ended.
fn run(apps: &Apps, accept: bool) -> (Receiver<Value>, Receiver<Result<(), Failure>>) {
    let (ios, mut twins) = (ios(apps), Twins::new(apps.0.clone()));
    let ((tx, states), (end, ended)) = (channel(), channel());
    std::thread::Builder::new()
        .spawn(move || {
            let mut tell = |s: &twin_core::setup::Setup| {
                let _ = tx.send(s.to_json()["setup"].clone());
            };
            let progress = Progress::new(ios.look(&twins, WITHIN), &mut tell);
            let linux = LinuxInstall::standard(None);
            let asked = Asked {
                accept,
                linux: &linux,
            };
            let _ = end.send(ios.bring(&mut twins, &asked, &progress));
        })
        .unwrap();
    (states, ended)
}

/// The next state in which step `i` is `state`.
fn until(states: &Receiver<Value>, i: usize, state: &str) -> Value {
    loop {
        let s = states.recv_timeout(WITHIN).unwrap();
        if s["steps"][i]["state"] == state {
            return s;
        }
    }
}

#[test]
fn xcode_is_waited_for_then_accepted_by_an_administrator_then_brings_ios() {
    let apps = Apps::new("setup");
    script(&apps.xcode().osascript, "exec /bin/sh -c \"$3\"");
    let (states, ended) = run(&apps, true);
    let s = until(&states, 0, "person");
    assert_eq!(s["ready"], false);
    assert_eq!(s["download"], Value::Null);
    let url = s["steps"][0]["act"]["url"].as_str().unwrap();
    assert!(url.starts_with("macappstore://"), "{url}");
    assert_eq!(s["steps"][1]["state"], "waiting");
    // Apple's own installer puts the application there, and that is all twin is told.
    apps.install("Xcode.app");
    let s = until(&states, 1, "person");
    assert_eq!(s["steps"][0]["state"], "done");
    assert_eq!(s["steps"][1]["act"]["run"], "admin");
    let s = until(&states, 2, "done");
    assert_eq!((&s["ready"], &s["download"]), (&true.into(), &0.into()));
    ended.recv_timeout(WITHIN).unwrap().unwrap();
}

#[test]
fn terms_accepted_elsewhere_are_seen_without_asking_again() {
    let apps = Apps::new("elsewhere");
    apps.install("Xcode.app");
    let (states, ended) = run(&apps, false);
    until(&states, 1, "person");
    fs::write(apps.0.join("accepted"), "").unwrap();
    fs::write(apps.0.join("traces/com.apple.dt.Xcode.plist"), "").unwrap();
    until(&states, 2, "done");
    ended.recv_timeout(WITHIN).unwrap().unwrap();
}

#[test]
fn an_administrator_who_says_no_ends_it_with_why() {
    let apps = Apps::new("no");
    apps.install("Xcode.app");
    script(
        &apps.xcode().osascript,
        "echo 'canceled (-128)' >&2; exit 1",
    );
    let (states, ended) = run(&apps, true);
    let s = until(&states, 1, "failed");
    assert!(s["steps"][1]["said"].as_str().unwrap().contains("told no"));
    assert_eq!(s["steps"][1]["act"], Value::Null);
    assert!(ended.recv_timeout(WITHIN).unwrap().is_err());
}
