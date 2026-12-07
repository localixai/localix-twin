//! `twin image install --os linux` (docs/CONTRACT.md T54), its second half: a bare Linux image
//! made ready with no hand on the screen. A clone boots once with the seed (cloud-init makes the
//! user and starts the agent, which announces itself), takes the desktop (`desktop.sh`), starts
//! again into it, takes the golden settings (`golden.sh`, the lab's wallpaper beside it), waits
//! until its desktop is drawn so a clone's first boot is quick, empties its machine identifier
//! (`finish.sh`), stops, and is kept as the image.

use crate::clock::now;
use crate::engine::Down;
use crate::twins::Twins;
use crate::twins_agent::ShRequest;
use std::time::{Duration, Instant};
use twin_core::bundle::Size;
use twin_core::code::{Code, Failure};

const DESKTOP: &str = include_str!("../../../images/linux/desktop.sh");
const GOLDEN: &str = include_str!("../../../images/linux/golden.sh");
const FINISH: &str = include_str!("../../../images/linux/finish.sh");
const WALLPAPER: &[u8] = include_bytes!("../../../images/linux/wallpaper/localix.jpg");

/// The guest's own wait for its desktop: the desktop's process for the logged-in user, then a
/// moment for its first picture. Runs in the guest, bounded by the request's timeout.
const DRAWN: &str = "until pgrep -u twin -x xfdesktop >/dev/null; do sleep 0.2; done; sleep 2";

impl Twins {
    /// Prepares image `name` from the bare Linux image `from`, saying each step; `from` stays.
    ///
    /// # Errors
    /// `exists`, `not_found`, `timeout`, `engine` or `guest` for a step that failed. Nothing is
    /// left behind on failure but `from`.
    pub fn image_prepare_linux(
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
        let made = self.linux_steps(&work, deadline, say).and_then(|()| {
            say("keeping it as the image");
            self.image_make(name, &work, Size::default()).map(|_| ())
        });
        let _ = self.remove(&work);
        made
    }

    fn linux_steps(
        &mut self,
        work: &str,
        deadline: Instant,
        say: &mut dyn FnMut(&str),
    ) -> Result<(), Failure> {
        say("first boot: cloud-init makes the user twin and starts the agent");
        let started = now();
        self.boot(work, deadline)?;
        say(&format!(
            "the agent is up {} s after the start",
            now().saturating_duration_since(started).as_secs()
        ));
        // The seed is read: later boots, and every clone, go without it.
        let vm = self.store.dir(&self.record(work)?.name).join("vm");
        let _ = std::fs::remove_file(vm.join(crate::vm_store::SEED));
        say("the desktop: Xfce on X11, LightDM logging twin in by itself");
        self.run_script(work, ("desktop", DESKTOP, true), deadline, say)?;
        self.restart(work, deadline)?;
        say("the golden settings: the look, quiet, no updates, a quick boot");
        self.put_data(work, WALLPAPER, "/tmp/localix.jpg")?;
        self.run_script(work, ("golden", GOLDEN, true), deadline, say)?;
        say("one more start, until the desktop is drawn, so a clone's first boot is quick");
        self.restart(work, deadline)?;
        let drawn = self.wait_desktop(work, deadline)?;
        say(&format!(
            "desktop drawn {} s after the agent was up",
            drawn.as_secs()
        ));
        self.run_script(work, ("finish", FINISH, true), deadline, say)?;
        say("stopping");
        self.down(work, Down::Stop)
    }

    fn restart(&mut self, name: &str, deadline: Instant) -> Result<(), Failure> {
        self.down(name, Down::Stop)?;
        self.boot(name, deadline)
    }

    /// Waits in the guest until its desktop runs and has drawn; answers how long that took.
    fn wait_desktop(&self, name: &str, deadline: Instant) -> Result<Duration, Failure> {
        let started = now();
        let left = deadline.saturating_duration_since(started);
        let req = ShRequest {
            command: DRAWN,
            timeout_ms: Some(u64::try_from(left.as_millis()).unwrap_or(u64::MAX)),
            ..ShRequest::default()
        };
        let (code, _) = self.sh(name, &req, None, &mut |_, _| {})?;
        if code == 0 {
            Ok(now().saturating_duration_since(started))
        } else {
            Err(Failure::new(
                Code::Guest,
                format!("waiting for the desktop exited {code}"),
            ))
        }
    }
}
