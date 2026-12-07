//! `twin image prepare` on Windows (docs/CONTRACT.md T61): a bare Windows image made ready with no
//! hand on the screen, through its agent with the network open. A clone starts cold and signs in,
//! takes the lab's wallpaper and the steps of `images/windows/` (`golden.ps1`, `dev.ps1`,
//! `lean.ps1`), restarts so the user signs in again and the scale holds, settles until ready
//! (T57), gives freed blocks back (`defrag C: /L`), and is saved running as the state `ready`
//! inside its disk; the image is kept from it and its clones start from that state.

use crate::clock::now;
use crate::twins::Twins;
use crate::twins_agent::ShRequest;
use std::time::{Duration, Instant};
use twin_core::bundle::Size;
use twin_core::code::{Code, Failure};

const GOLDEN: &str = include_str!("../../../images/windows/golden.ps1");
const DEV: &str = include_str!("../../../images/windows/dev.ps1");
const LEAN: &str = include_str!("../../../images/windows/lean.ps1");
/// The lab's wallpaper: the Linux image's picture, kept in one place.
const WALLPAPER: &[u8] = include_bytes!("../../../images/linux/wallpaper/localix.jpg");
/// Where `golden.ps1` reads the wallpaper from.
const WALLPAPER_AT: &str = r"C:\Windows\Web\Wallpaper\localix\localix.jpg";
/// Where a step is put before it runs.
const STEPS_AT: &str = r"C:\Windows\Temp";

/// The steps, in order: their name, their script and what is said before each.
const STEPS: [(&str, &str, &str); 3] = [
    (
        "golden",
        GOLDEN,
        "the golden settings: dark, the wallpaper, updates paused, quiet",
    ),
    (
        "dev",
        DEV,
        "the developer's tools: Git and Node.js through winget",
    ),
    ("lean", LEAN, "lean: search indexing off"),
];

impl Twins {
    /// Prepares Windows image `name` from the bare image `from`, saying each step; `from` stays.
    ///
    /// # Errors
    /// `exists`, `not_found`, `timeout`, `engine` or `guest` for a step that failed. Nothing is
    /// left behind on failure but `from`.
    pub fn image_prepare_windows(
        &mut self,
        name: &str,
        from: &str,
        timeout: Duration,
        say: &mut dyn FnMut(&str),
    ) -> Result<(), Failure> {
        let deadline = now() + timeout;
        if self.store.images().join(name).exists() {
            return Err(Failure::new(Code::Exists, format!("image {name} exists")));
        }
        let work = format!("{name}-prepare");
        self.create(&work, from, Size::default())?;
        let made = self.windows_steps(&work, deadline, say).and_then(|()| {
            say("keeping it as the image, its clones starting from the state ready");
            self.image_make(name, &work, Size::default())?;
            // The image holds `ready`: its clones load it, never boot cold (T62).
            let image = self.store.images().join(name);
            let _ = std::fs::remove_file(image.join(crate::qemu_store::BOOTED));
            Ok(())
        });
        let _ = self.remove(&work);
        made
    }

    fn windows_steps(
        &mut self,
        work: &str,
        deadline: Instant,
        say: &mut dyn FnMut(&str),
    ) -> Result<(), Failure> {
        say("first start: Windows signs twin in and the agent announces itself");
        self.boot(work, deadline)?;
        self.put_data(work, WALLPAPER, WALLPAPER_AT)?;
        for (what, script, said) in STEPS {
            say(said);
            self.run_ps1(work, (what, script), deadline, say)?;
        }
        say("restarting, so twin signs in again and the scale holds");
        self.down(work, crate::engine::Down::Stop)?;
        self.boot(work, deadline)?;
        say("giving freed blocks back");
        self.run_command(
            work,
            "defrag C: /L | Out-Null; exit $LASTEXITCODE",
            deadline,
            say,
        )?;
        say("saving the running machine as the state ready");
        let dir = self.store.dir(&self.record(work)?.name);
        crate::vz_runner::control(&dir, crate::vz_runner::Command::SaveReady)
    }

    /// Puts `script` in and runs it with `sh`, its lines said as they come; its exit must be 0.
    fn run_ps1(
        &self,
        name: &str,
        (what, script): (&str, &str),
        deadline: Instant,
        say: &mut dyn FnMut(&str),
    ) -> Result<(), Failure> {
        let path = format!(r"{STEPS_AT}\twin-{what}.ps1");
        self.put_data(name, script.as_bytes(), &path)?;
        self.run_command(name, &format!("& '{path}'"), deadline, say)
            .map_err(|f| Failure::new(f.code, format!("{what}.ps1: {}", f.message)))
    }

    /// Runs `command` (text of this module's own, never a profile's) with `sh` until `deadline`.
    fn run_command(
        &self,
        name: &str,
        command: &str,
        deadline: Instant,
        say: &mut dyn FnMut(&str),
    ) -> Result<(), Failure> {
        let left = deadline.saturating_duration_since(now());
        let req = ShRequest {
            command,
            timeout_ms: Some(u64::try_from(left.as_millis()).unwrap_or(u64::MAX)),
            ..ShRequest::default()
        };
        let mut said = Vec::new();
        let (code, _) = self.sh(name, &req, None, &mut |_, b| said.extend_from_slice(b))?;
        for line in String::from_utf8_lossy(&said)
            .lines()
            .filter(|l| !l.trim().is_empty())
        {
            say(line.trim_end());
        }
        if code == 0 {
            Ok(())
        } else {
            Err(Failure::new(Code::Guest, format!("exited {code}")))
        }
    }
}
