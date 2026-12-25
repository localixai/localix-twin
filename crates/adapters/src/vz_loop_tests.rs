//! Tests of the runner's loop on a machine that is only a list of what was asked of it.

use super::{Held, Msg, shut_down, wait};
use crate::run_lock::{RunLock, is_held};
use crate::vm_store::STATE;
use crate::vz_control::{Command, Reply};
use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_vz::Event;

/// A machine whose save fails while `full`, leaving half a state behind.
#[derive(Default)]
struct Fake {
    full: bool,
    stuck: bool,
    asked: Mutex<Vec<&'static str>>,
}

impl Fake {
    fn note(&self, what: &'static str) {
        self.asked.lock().unwrap().push(what);
    }
    fn asked(&self) -> Vec<&'static str> {
        self.asked.lock().unwrap().clone()
    }
}

impl Held for Fake {
    fn ask_shutdown(&self) -> bool {
        self.note("ask");
        true
    }
    fn suspend(&self, to: &Path) -> Result<(), Failure> {
        self.note("suspend");
        std::fs::write(to, "half").map_err(|e| Failure::new(Code::Engine, e.to_string()))?;
        if self.full {
            return Err(Failure::new(Code::Engine, "saving the state: no space"));
        }
        Ok(())
    }
    fn resume(&self) -> Result<(), Failure> {
        self.note("resume");
        if self.stuck {
            return Err(Failure::new(Code::Engine, "resuming: no"));
        }
        Ok(())
    }
    fn stop(&self) -> Result<(), Failure> {
        self.note("stop");
        Ok(())
    }
}

/// The loop on a thread of its own, and what it answers.
struct Runner {
    dir: PathBuf,
    fake: Arc<Fake>,
    tx: Sender<Msg>,
    ended: Receiver<Result<(), Failure>>,
}

impl Runner {
    fn start(name: &str, fake: Fake) -> Self {
        let dir = std::env::temp_dir().join(format!("twin-loop-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = Arc::new(fake);
        let ((tx, rx), (end, ended)) = (channel(), channel());
        let (d, f) = (dir.clone(), Arc::clone(&fake));
        crate::vz_runner::spawn("loop", move || {
            let hold = RunLock::take(&d);
            let _ = end.send(hold.and_then(|h| wait(&d, &*f, &rx).tell(h)));
        })
        .unwrap();
        Self {
            dir,
            fake,
            tx,
            ended,
        }
    }

    /// Sends a command; its caller's end of the connection.
    fn send(&self, cmd: Command) -> BufReader<UnixStream> {
        let (ours, theirs) = UnixStream::pair().unwrap();
        ours.set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        self.tx.send(Msg::Control(cmd, Reply::to(theirs))).unwrap();
        BufReader::new(ours)
    }

    /// Waits for the loop's end, which must be no failure.
    fn ends_well(&self) {
        let ended = self.ended.recv_timeout(Duration::from_secs(10));
        ended.unwrap().unwrap();
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn answer(mut c: BufReader<UnixStream>) -> String {
    let mut line = String::new();
    c.read_line(&mut line).unwrap();
    line
}

#[test]
fn a_suspend_that_fails_leaves_the_machine_running() {
    let full = Fake {
        full: true,
        ..Fake::default()
    };
    let r = Runner::start("full", full);
    let said = answer(r.send(Command::Suspend));
    assert!(said.contains("no space; the twin runs on"), "{said}");
    assert_eq!(r.fake.asked(), ["suspend", "resume"]);
    assert!(!r.dir.join(STATE).exists(), "half a state is no state");
    // The loop still answers, and ends as it would have.
    r.tx.send(Msg::Vm(Event::GuestStopped)).unwrap();
    r.ends_well();
}

#[test]
fn a_machine_that_does_not_resume_can_still_be_killed() {
    let stuck = Fake {
        full: true,
        stuck: true,
        ..Fake::default()
    };
    let r = Runner::start("stuck", stuck);
    let said = answer(r.send(Command::Suspend));
    assert!(said.contains("--force"), "{said}");
    assert!(answer(r.send(Command::Kill)).contains("\"ok\":true"));
    r.ends_well();
    assert_eq!(r.fake.asked(), ["suspend", "resume", "stop"]);
}

#[test]
fn a_suspend_that_saves_keeps_the_state_and_stops() {
    let r = Runner::start("saved", Fake::default());
    assert!(answer(r.send(Command::Suspend)).contains("\"ok\":true"));
    assert!(!is_held(&r.dir), "the next command finds it stopped");
    r.ends_well();
    assert_eq!(r.fake.asked(), ["suspend", "stop"]);
    assert!(r.dir.join(STATE).exists());
}

#[test]
fn a_kill_ends_a_guest_that_is_slow_to_shut_down() {
    let r = Runner::start("slow", Fake::default());
    let stop = r.send(Command::Stop);
    let again = r.send(Command::Stop);
    let saved = r.send(Command::Suspend);
    let kill = r.send(Command::Kill);
    assert!(answer(saved).contains("shutting down"));
    for asked in [stop, again, kill] {
        let said = answer(asked);
        assert!(said.contains("\"ok\":true"), "{said}");
    }
    r.ends_well();
    assert_eq!(r.fake.asked(), ["ask", "stop"], "asked once, then killed");
}

#[test]
fn asking_again_does_not_put_off_the_plug() {
    let fake = Fake::default();
    let (tx, rx) = channel();
    let (done, over) = channel::<()>();
    crate::vz_runner::spawn("asks", move || {
        let mut kept = Vec::new();
        while over.recv_timeout(Duration::from_millis(20)).is_err() {
            let (ours, theirs) = UnixStream::pair().unwrap();
            kept.push(ours);
            if tx
                .send(Msg::Control(Command::Stop, Reply::to(theirs)))
                .is_err()
            {
                return;
            }
        }
    })
    .unwrap();
    let (_ours, theirs) = UnixStream::pair().unwrap();
    let start = crate::clock::now();
    let (r, owed) = shut_down(&fake, &rx, Reply::to(theirs), Duration::from_millis(200));
    r.unwrap();
    assert!(owed.len() > 1, "everybody who asked is answered");
    assert!(crate::clock::ms_since(start) < 5000);
    assert_eq!(fake.asked(), ["ask", "stop"]);
    drop(done);
}
