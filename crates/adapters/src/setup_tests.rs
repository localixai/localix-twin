//! Tests of how a setup's state is said, and that a look at an empty home finds everything missing.

use super::{Asked, Progress, room};
use crate::twins::Twins;
use crate::twins_linux::LinuxInstall;
use std::path::Path;
use twin_core::code::{Code, Failure};
use twin_core::record::Os;
use twin_core::setup::{Load, Setup, State, Step};

fn state() -> Setup {
    let load = Load::Bytes {
        received: 0,
        size: 1000,
    };
    Setup {
        os: Os::Linux,
        licenses: &[],
        steps: vec![
            Step::new("one", "One", false, load),
            Step::new("two", "Two", false, Load::None),
        ],
    }
}

#[test]
fn each_change_is_said_once_and_bytes_a_few_times_a_second() {
    let mut said = Vec::new();
    let mut tell = |s: &Setup| said.push(s.clone());
    let p = Progress::new(state(), &mut tell);
    p.step("one", || {
        for have in 1..=1000 {
            p.go_on("one", |s| {
                s.load = Load::Bytes {
                    received: have,
                    size: 1000,
                };
            });
        }
        Ok(())
    })
    .unwrap();
    // Said again, it is no change.
    p.change("one", |s| s.state = State::Done);
    drop(p);
    let states: Vec<State> = said.iter().map(|s| s.steps[0].state).collect();
    assert_eq!(states, [State::Waiting, State::Running, State::Done]);
    assert_eq!(said[2].download(), Some(0));
}

#[test]
fn a_step_that_fails_says_why_and_one_that_is_done_is_not_done_again() {
    let mut said = Vec::new();
    let mut tell = |s: &Setup| said.push(s.clone());
    let p = Progress::new(state(), &mut tell);
    let failed = p.step("one", || {
        Err(Failure::new(Code::Engine, "the disk is full"))
    });
    assert_eq!(failed.unwrap_err().message, "the disk is full");
    p.change("two", |s| s.state = State::Done);
    p.step("two", || panic!("done already")).unwrap();
    drop(p);
    let last = said.last().unwrap();
    assert_eq!(last.steps[0].state, State::Failed);
    assert_eq!(last.steps[0].said.as_deref(), Some("the disk is full"));
}

#[test]
fn an_empty_home_needs_everything_and_nothing_is_written_to_look() {
    let home = std::env::temp_dir().join(format!("twin-setup-look-{}", std::process::id()));
    let twins = Twins::new(home.clone());
    let linux = twins.setup_look(Os::Linux).unwrap();
    assert!(!linux.ready());
    assert_eq!(linux.download(), Some(209_649_664));
    assert_eq!(
        twins.setup_look(Os::Macos).unwrap_err().code,
        Code::Unsupported
    );
    assert!(!home.exists());
}

#[test]
fn a_disk_without_room_is_said_before_anything_comes() {
    let e = room(Path::new("/"), u64::MAX / 2).unwrap_err();
    assert!(e.message.contains("free on this disk"), "{}", e.message);
    room(Path::new("/no such folder"), u64::MAX).unwrap();
}

#[test]
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn android_waits_for_its_terms_and_does_nothing_before() {
    let home = std::env::temp_dir().join(format!("twin-setup-terms-{}", std::process::id()));
    let mut twins = Twins::new(home.clone());
    if twins.setup_look(Os::Android).unwrap().ready() {
        // This Mac has an Android SDK with a device: there is nothing to accept.
        return;
    }
    let linux = LinuxInstall::standard(None);
    let asked = Asked {
        accept: false,
        linux: &linux,
    };
    let mut said = 0;
    let e = twins.setup(Os::Android, &asked, &mut |_| said += 1);
    assert_eq!(e.unwrap_err().code, Code::Consent);
    assert_eq!(said, 0);
    assert!(!home.exists());
}
