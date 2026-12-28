//! `twin setup` (docs/CONTRACT.md T69): what an OS's twins need on this Mac, looked at in an instant
//! and brought when a person asked for it, step by step, each change said as the whole state. The
//! same look finds what an update, a deleted file or a cut download took away, and the same steps
//! bring only that. What each OS needs is its own strategy, picked here alone.

use crate::clock::now;
use crate::setup_android::Android;
use crate::setup_ios::Ios;
use crate::setup_linux::Linux;
use crate::twins::Twins;
use crate::twins_linux::LinuxInstall;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use twin_core::code::{Code, Failure};
use twin_core::record::Os;
use twin_core::setup::{Load, Setup, State, Step};
use twin_core::units::size;

/// While bytes come, the state is said again this long after it was last said.
const EACH: Duration = Duration::from_millis(250);
/// How long a program may take to answer where the state is only shown.
const AT_ONCE: Duration = Duration::from_millis(400);
/// The same where something is done about it: a simulator service that has just started is slow.
const PATIENT: Duration = Duration::from_secs(60);

/// Hears the whole state each time something in it changes.
pub type Tell<'a> = &'a mut (dyn FnMut(&Setup) + Send);

/// What the person said with their request.
pub struct Asked<'a> {
    /// They accept the terms the state names.
    pub accept: bool,
    /// How a first Linux image is made.
    pub linux: &'a LinuxInstall,
}

/// What one OS's twins need.
pub(crate) trait Needs {
    /// How it stands: no network, nothing changed. What has to be asked of a program and does not
    /// answer `within` that time counts as missing.
    fn look(&self, twins: &Twins, within: Duration) -> Setup;
    /// Why nothing may be brought yet.
    fn refuse(&self, _: &Twins, _: &Asked<'_>) -> Result<(), Failure> {
        Ok(())
    }
    /// Brings what is missing, step by step.
    fn bring(
        &self,
        twins: &mut Twins,
        asked: &Asked<'_>,
        progress: &Progress<'_>,
    ) -> Result<(), Failure>;
}

fn needs(os: Os) -> Result<Box<dyn Needs>, Failure> {
    match os {
        Os::Linux => Ok(Box::new(Linux)),
        Os::Android => Ok(Box::new(Android)),
        Os::Ios => Ok(Box::new(Ios::here())),
        Os::Macos => Err(Failure::new(
            Code::Unsupported,
            "a macOS twin is made from an image: `twin image install <name>` brings it",
        )),
    }
}

struct Told<'a> {
    setup: Setup,
    tell: Tell<'a>,
    /// What was said last, and when.
    last: Option<(Setup, Instant)>,
}

/// The state of a setup under way, said whenever it changes.
pub(crate) struct Progress<'a>(Mutex<Told<'a>>);

impl<'a> Progress<'a> {
    pub(crate) fn new(setup: Setup, tell: Tell<'a>) -> Self {
        let told = Self(Mutex::new(Told {
            setup,
            tell,
            last: None,
        }));
        told.held().say();
        told
    }

    fn held(&self) -> MutexGuard<'_, Told<'a>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes step `id` and says so.
    pub(crate) fn change(&self, id: &str, how: impl FnOnce(&mut Step)) {
        let mut t = self.held();
        if let Some(step) = t.setup.step(id) {
            how(step);
        }
        t.say();
    }

    /// Changes step `id` as its bytes come, which is said a few times a second at most.
    pub(crate) fn go_on(&self, id: &str, how: impl FnOnce(&mut Step)) {
        let mut t = self.held();
        if let Some(step) = t.setup.step(id) {
            how(step);
        }
        if t.last
            .as_ref()
            .is_none_or(|(_, at)| now().saturating_duration_since(*at) >= EACH)
        {
            t.say();
        }
    }

    /// What step `id` does now, in words.
    pub(crate) fn said(&self, id: &str, words: &str) {
        self.change(id, |s| s.said = Some(words.to_owned()));
    }

    /// Does the `work` of step `id` unless it is done already, and says how that ends.
    pub(crate) fn step(
        &self,
        id: &str,
        work: impl FnOnce() -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        let done = self
            .held()
            .setup
            .step(id)
            .is_some_and(|s| s.state == State::Done);
        if done {
            return Ok(());
        }
        self.change(id, |s| {
            // One the person is asked for stays theirs until it is done.
            if s.state != State::Person {
                s.state = State::Running;
                s.said = None;
            }
        });
        let ended = work();
        self.change(id, |s| {
            s.act = None;
            match &ended {
                Ok(()) => {
                    s.state = State::Done;
                    s.said = None;
                    if let Load::Bytes { received, size } = &mut s.load {
                        *received = *size;
                    }
                }
                Err(e) => {
                    s.state = State::Failed;
                    s.said = Some(e.message.clone());
                }
            }
        });
        ended
    }
}

impl Told<'_> {
    fn say(&mut self) {
        if self.last.as_ref().is_some_and(|(s, _)| *s == self.setup) {
            return;
        }
        (self.tell)(&self.setup);
        self.last = Some((self.setup.clone(), now()));
    }
}

/// Room left on the disk for more than what is brought, so the Mac itself goes on working.
const SPARE: u64 = 1_000_000_000;

/// Refuses to start what the disk that holds `at` has no room for.
///
/// # Errors
/// `engine`, naming what is needed and what there is.
pub(crate) fn room(at: &Path, needed: u64) -> Result<(), Failure> {
    let Ok(disk) = nix::sys::statvfs::statvfs(at) else {
        // Not known: the disk says it itself when it is full.
        return Ok(());
    };
    let free = wide(disk.blocks_available()).saturating_mul(disk.fragment_size());
    let needed = needed.saturating_add(SPARE);
    if free >= needed {
        return Ok(());
    }
    Err(Failure::new(
        Code::Engine,
        format!(
            "it needs {} free on this disk, and there are {}",
            size(needed),
            size(free)
        ),
    ))
}

/// A count of blocks, which macOS keeps in 32 bits and Linux in 64.
fn wide(blocks: impl Into<u64>) -> u64 {
    blocks.into()
}

impl Twins {
    /// How what twins of `os` need stands on this Mac; changes nothing and asks no network.
    ///
    /// # Errors
    /// `unsupported` for macOS, whose twins come from an image.
    pub fn setup_look(&self, os: Os) -> Result<Setup, Failure> {
        Ok(needs(os)?.look(self, AT_ONCE))
    }

    /// As [`Twins::setup_look`], with time for everything to answer.
    pub(crate) fn setup_state(&self, os: Os) -> Result<Setup, Failure> {
        Ok(needs(os)?.look(self, PATIENT))
    }

    /// Brings what twins of `os` need and this Mac does not have; `tell` hears the whole state at
    /// each change. Steps for a person are waited for.
    ///
    /// # Errors
    /// `unsupported` for macOS or a Mac without Apple silicon, `consent` when terms are to be accepted
    /// first, then the failure of the step that was not done.
    pub fn setup(&mut self, os: Os, asked: &Asked<'_>, tell: Tell<'_>) -> Result<(), Failure> {
        let needs = needs(os)?;
        let there = needs.look(self, PATIENT);
        if !there.ready() {
            if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
                return Err(Failure::new(
                    Code::Unsupported,
                    "twin sets up a Mac with Apple silicon",
                ));
            }
            needs.refuse(self, asked)?;
            self.store.make_home()?;
        }
        let ready = there.ready();
        let progress = Progress::new(there, tell);
        if ready {
            return Ok(());
        }
        needs.bring(self, asked, &progress)
    }
}

#[cfg(test)]
#[path = "setup_tests.rs"]
mod tests;
