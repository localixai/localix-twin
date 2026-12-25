//! `twin image warm` (docs/CONTRACT.md T65): a macOS image's machine booted once, until its desktop
//! is drawn and its services have settled, and saved as it runs, so the image's new twins resume
//! it instead of booting.

use crate::clock::now;
use crate::engine::Down;
use crate::image_making::Step;
use crate::twins::Twins;
use crate::twins_agent::ShRequest;
use crate::vm_store;
use std::time::Duration;
use twin_core::bundle::Size;
use twin_core::code::{Code, Failure};
use twin_core::name::TwinName;
use twin_core::shell::Stream;

/// The guest's own wait after its desktop is drawn: the services every boot starts are over, so
/// no twin that resumes this machine pays for them again.
const SETTLE: &str = "sleep 20";

impl Twins {
    /// Gives image `name` its warm start, replacing the one it had; `say` hears the steps.
    ///
    /// # Errors
    /// `invalid_name`, `not_found`, `unsupported` for an image of another OS, `timeout`, or the
    /// failure of a step; the image is then as it was.
    pub fn image_warm(
        &mut self,
        name: &str,
        within: Duration,
        say: &mut dyn FnMut(&str),
    ) -> Result<(), Failure> {
        let image = self.store.images().join(TwinName::parse(name)?.as_str());
        if !vm_store::read(&image)?.can_suspend() {
            return Err(Failure::new(
                Code::Unsupported,
                "only a macOS image starts warm: the framework cannot resume a Linux machine, \
                 which boots in seconds",
            ));
        }
        let _making = self.making(name, say)?;
        self.warm_steps(name, within, say)
    }

    /// Warms image `name`, whose making the caller holds.
    pub(crate) fn warm_steps(
        &mut self,
        name: &str,
        within: Duration,
        say: &mut dyn FnMut(&str),
    ) -> Result<(), Failure> {
        let deadline = now() + within;
        let image = self.store.images().join(name);
        let work = self.create_work((name, Step::Warm), name, Size::default())?;
        let made = (|| {
            say("starting the image's machine");
            self.boot(&work, deadline)?;
            self.wait_drawn(&work, deadline)?;
            say("the desktop is drawn; letting its services settle");
            let settle = ShRequest {
                command: SETTLE,
                timeout_ms: Some(60_000),
                ..ShRequest::default()
            };
            self.sh(&work, &settle, None, &mut |_: Stream, _| {})?;
            say("saving it as it runs");
            self.down(&work, Down::Suspend)?;
            let vm = self.store.dir(&self.record(&work)?.name).join("vm");
            crate::vz_warm::keep(&image, &vm)
        })();
        if made.is_err() {
            let _ = self.down(&work, Down::Kill);
        }
        let _ = self.remove(&work);
        made
    }
}
