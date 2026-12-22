//! `twin image prepare` (docs/CONTRACT.md T43): a bare macOS install made into the one ready
//! image with no hand on the screen. A clone of the source is written while stopped (the agent,
//! `seed.sh`, `lean.sh` and a first-boot daemon), started (the user, autologin and the agent, then
//! a restart into the user's session), stopped again for the agent's privacy grants, started for
//! the developer, golden and lean steps, stopped to clear what the tools' install left for a
//! person, started once more until its desktop is drawn (so clones show it at ready), stopped,
//! and kept as the image.

use crate::clock::now;
use crate::engine::{Down, Up};
use crate::twins::Twins;
use crate::twins_agent::ShRequest;
use crate::vm_disk::{self, Mounted};
use std::path::Path;
use std::time::{Duration, Instant};
use twin_core::bundle::{DisplaySize, Size};
use twin_core::code::{Code, Failure};
use twin_core::prepare::{self, AGENT_ID, BORROWED, BORROWED_COPY, SETUP_DONE, SHARED};
use twin_core::shell::Stream;

/// The steps of the image, carried in `twin` so it needs no checkout (images/macos).
const SEED: &str = include_str!("../../../images/macos/seed.sh");
const GOLDEN: &str = include_str!("../../../images/macos/golden.sh");
const DEV: &str = include_str!("../../../images/macos/dev.sh");
const LEAN: &str = include_str!("../../../images/macos/lean.sh");
const WALLPAPER: &[u8] = include_bytes!("../../../images/macos/wallpaper/localix.heic");

/// How an image is prepared.
#[derive(Clone, Copy, Debug)]
pub struct Prepare {
    /// The image's memory in MiB.
    pub memory_mib: u64,
    /// The display.
    pub display: DisplaySize,
    /// How long it may take in all.
    pub timeout: Duration,
}

fn engine(what: &str, why: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {why}"))
}

/// This `twin`, signed as the guest's agent (`ai.localix.twin`), at `to`.
pub(crate) fn signed_agent(to: &Path) -> Result<(), Failure> {
    let me = std::env::current_exe().map_err(|e| engine("cannot find this twin", e))?;
    std::fs::copy(&me, to).map_err(|e| engine("cannot copy this twin", e))?;
    let out = std::process::Command::new("codesign")
        .args(["--force", "--sign", "-", "--identifier", AGENT_ID])
        .arg(to)
        .output()
        .map_err(|e| engine("cannot run codesign", e))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(engine(
            "codesign failed",
            String::from_utf8_lossy(&out.stderr).trim(),
        ))
    }
}

/// Writes the first boot onto a fresh install's Data volume.
fn first_boot(m: &Mounted) -> Result<(), Failure> {
    let root = m.root();
    if !root.join(BORROWED).is_file() || root.join(SETUP_DONE).exists() {
        return Err(Failure::usage(
            "the source is not a fresh install (it was started before): prepare an image `twin image install` made",
        ));
    }
    let shared = root.join(SHARED);
    std::fs::create_dir_all(&shared)
        .map_err(|e| engine("cannot make the first boot's folder", e))?;
    let put = |name: &str, bytes: &[u8]| {
        std::fs::write(shared.join(name), bytes)
            .map_err(|e| engine(&format!("cannot write {name}"), e))
    };
    signed_agent(&shared.join("twin"))?;
    put("seed.sh", SEED.as_bytes())?;
    put("lean.sh", LEAN.as_bytes())?;
    std::fs::copy(root.join(BORROWED), root.join(BORROWED_COPY))
        .map_err(|e| engine("cannot keep the borrowed daemon", e))?;
    vm_disk::rewrite(&root.join(BORROWED), prepare::first_boot_plist().as_bytes())?;
    std::fs::write(root.join(SETUP_DONE), b"")
        .map_err(|e| engine("cannot mark Setup Assistant done", e))
}

/// The agent's privacy grants, written while the twin is stopped.
fn grants(m: &Mounted) -> Result<(), Failure> {
    let (sys, user) = (
        m.root().join(prepare::SYSTEM_TCC),
        m.root().join(prepare::USER_TCC),
    );
    if !sys.is_file() || !user.is_file() {
        return Err(engine(
            "no privacy database yet",
            "the user never logged in",
        ));
    }
    vm_disk::sql(&sys, &prepare::system_grants())?;
    vm_disk::sql(&user, &prepare::user_grants())
}

/// Clears what the tools' install left for a person (the update follow-up and its badge) and
/// locks the follow-up store, so the update scan every boot makes cannot post it again.
fn clear_followups(m: &Mounted) -> Result<(), Failure> {
    let db = m.root().join(prepare::FOLLOWUPS);
    if db.is_file() {
        vm_disk::sql(&db, prepare::FOLLOWUPS_CLEAR)?;
        vm_disk::lock(&db)?;
    }
    for (path, key) in prepare::CLEARED_KEYS {
        vm_disk::remove_key(&m.root().join(path), key)?;
    }
    Ok(())
}

/// Approves the agent's screen captures without the picker (`prepare::CAPTURE_APPROVAL`), while
/// the twin is stopped; the user's container is made if the user never captured.
///
/// # Errors
/// `engine` when the file cannot be written.
pub(crate) fn approve_capture(m: &Mounted) -> Result<(), Failure> {
    let path = m.root().join(prepare::CAPTURE_APPROVALS);
    if path.is_file() {
        return vm_disk::rewrite(&path, prepare::CAPTURE_APPROVAL.as_bytes());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| engine("cannot make the capture approvals' folder", e))?;
    }
    std::fs::write(&path, prepare::CAPTURE_APPROVAL)
        .map_err(|e| engine("cannot write the capture approvals", e))
}

impl Twins {
    /// Prepares image `name` from the fresh install `from` (T43), saying each step.
    ///
    /// # Errors
    /// `invalid_name`, `exists`, `not_found`, `usage` for a source that was started, `timeout`,
    /// `engine` or `guest` for a step that failed. Nothing is left behind on failure.
    pub fn image_prepare(
        &mut self,
        name: &str,
        from: &str,
        how: &Prepare,
        say: &mut dyn FnMut(&str),
    ) -> Result<(), Failure> {
        let deadline = now() + how.timeout;
        let image = self
            .store
            .images()
            .join(twin_core::name::TwinName::parse(name)?.as_str());
        if image.exists() {
            return Err(Failure::new(Code::Exists, format!("image {name} exists")));
        }
        let work = format!("{name}-prepare");
        let size = Size {
            cpus: None,
            memory_mib: Some(how.memory_mib),
            display: Some(how.display),
        };
        self.create(&work, from, size)?;
        let made = self.prepare_in(&work, deadline, say).and_then(|()| {
            say("keeping it as the image");
            self.image_make(name, &work, Size::default()).map(|_| ())
        });
        let _ = self.remove(&work);
        made?;
        // The image is whole without its warm start (T65), so a failure here takes nothing away.
        let left = deadline.saturating_duration_since(now());
        if let Err(e) = self.image_warm(name, left, say) {
            say(&format!(
                "no warm start ({}): its twins boot; `twin image warm {name}` tries again",
                e.message
            ));
        }
        Ok(())
    }

    fn prepare_in(
        &mut self,
        work: &str,
        deadline: Instant,
        say: &mut dyn FnMut(&str),
    ) -> Result<(), Failure> {
        let vm = self.store.dir(&self.record(work)?.name).join("vm");
        let mount = vm.join("mnt");
        say("writing the agent and the first boot onto the stopped disk");
        let m = Mounted::open(&vm.join(crate::vm_store::DISK), &mount)?;
        first_boot(&m)?;
        m.close()?;
        say("first boot: the user twin, autologin and the agent, then a restart into the session");
        self.boot(work, deadline)?;
        say("allowing the agent Accessibility, Screen Recording and Automation");
        self.down(work, Down::Stop)?;
        let m = Mounted::open(&vm.join(crate::vm_store::DISK), &mount)?;
        grants(&m)?;
        m.close()?;
        self.boot(work, deadline)?;
        say("the developer tools, the golden settings, the services nobody at the screen uses off");
        self.run_script(work, ("dev", DEV, false), deadline, say)?;
        self.put_data(work, WALLPAPER, "/tmp/localix.heic")?;
        self.run_script(work, ("golden", GOLDEN, false), deadline, say)?;
        self.run_script(work, ("lean", LEAN, false), deadline, say)?;
        say("clearing the update notice the tools' install left, approving the agent's captures");
        self.down(work, Down::Stop)?;
        let m = Mounted::open(&vm.join(crate::vm_store::DISK), &mount)?;
        clear_followups(&m)?;
        approve_capture(&m)?;
        m.close()?;
        say("one more start, until the desktop is drawn, so a clone's first boot is quick");
        self.boot(work, deadline)?;
        let drawn = self.wait_drawn(work, deadline)?;
        say(&format!(
            "desktop drawn {} s after the agent was up",
            drawn.as_secs()
        ));
        say("stopping");
        self.down(work, Down::Stop)
    }

    /// Waits until the twin's screen shows its desktop (the Dock with its icons, T43); answers how
    /// long that took.
    pub(crate) fn wait_drawn(
        &mut self,
        name: &str,
        deadline: Instant,
    ) -> Result<Duration, Failure> {
        let rec = self.record(name)?;
        let started = now();
        let waited = self
            .session(&rec)?
            .wait_for(deadline, twin_core::desktop::drawn);
        match waited {
            Err(e) if e.code == Code::Timeout => Err(Failure::new(
                Code::Timeout,
                "the desktop was not drawn (no Dock on the screen) within the timeout",
            )),
            other => other.map(|()| now().saturating_duration_since(started)),
        }
    }

    /// Starts `name` and waits for its agent until `deadline`.
    pub(crate) fn boot(&mut self, name: &str, deadline: Instant) -> Result<(), Failure> {
        self.up(
            name,
            &Up {
                fresh: true,
                shares: Vec::new(),
            },
        )?;
        self.wait_ready(name, deadline.saturating_duration_since(now()))
            .map(|_| ())
    }

    /// Puts `script` in and runs it with `sh` (as root with `sudo`), its lines said as they come;
    /// its exit must be 0.
    pub(crate) fn run_script(
        &self,
        name: &str,
        (what, script, sudo): (&str, &str, bool),
        deadline: Instant,
        say: &mut dyn FnMut(&str),
    ) -> Result<(), Failure> {
        let path = format!("/tmp/{what}.sh");
        self.put_data(name, script.as_bytes(), &path)?;
        let command = format!("sh {path}");
        let left = deadline.saturating_duration_since(now());
        let req = ShRequest {
            command: &command,
            timeout_ms: Some(u64::try_from(left.as_millis()).unwrap_or(u64::MAX)),
            sudo,
            ..ShRequest::default()
        };
        let mut said = Vec::new();
        let (code, _) = self.sh(name, &req, None, &mut |s, b| {
            if s == Stream::Out {
                said.extend_from_slice(b);
                while let Some(i) = said.iter().position(|&c| c == b'\n') {
                    let line: Vec<u8> = said.drain(..=i).collect();
                    say(String::from_utf8_lossy(&line).trim_end());
                }
            }
        })?;
        if code == 0 {
            Ok(())
        } else {
            Err(Failure::new(
                Code::Guest,
                format!("{what}.sh exited {code}"),
            ))
        }
    }
}
