//! Choosing what a twin starts from by the OS asked for (docs/CONTRACT.md T55): an agent says
//! `create <name> --os linux` and gets a Linux twin, from the newest image of that OS, made once
//! when there is none and it can be made unattended (Linux, in about two minutes); macOS takes
//! half an hour and Apple's download, so its first image is the person's to start. Also where
//! `image install` and `image prepare` go for each guest OS: the bundle's platform picks, here
//! alone.

use crate::twins::Twins;
use crate::twins_linux::LinuxInstall;
use crate::twins_prepare::Prepare;
use crate::vm_store;
use std::fs;
use std::time::{Duration, SystemTime};
use twin_core::bundle::{Platform, Size};
use twin_core::code::{Code, Failure};
use twin_core::record::{Os, Record};

/// The Linux image `create --os linux` makes when there is none.
pub const LINUX_IMAGE: &str = "ubuntu";
/// How long making it may take.
const LINUX_TIMEOUT: Duration = Duration::from_secs(30 * 60);

impl Twins {
    /// The image a twin of `os` starts from when none is named: the newest ready image of that OS
    /// (a `-bare` one is a source to prepare, never to start from).
    #[must_use]
    pub fn default_image(&self, os: Os) -> Option<String> {
        let images = self.store.images();
        self.images()
            .into_iter()
            .filter(|(n, b)| b.os() == os && !n.ends_with("-bare"))
            .max_by_key(|(n, _)| {
                fs::metadata(images.join(n).join(vm_store::VM_JSON))
                    .and_then(|m| m.modified())
                    .unwrap_or(SystemTime::UNIX_EPOCH)
            })
            .map(|(n, _)| n)
    }

    /// Makes the ready Linux image `name` (T54): the bare image (the cloud image, cached),
    /// prepared, and the bare one removed; with `bare`, only the bare image as `name`.
    ///
    /// # Errors
    /// As the bare install and the prepare; a failed prepare leaves `<name>-bare` to prepare again.
    pub fn image_install_linux(
        &mut self,
        name: &str,
        how: &LinuxInstall,
        (bare, timeout): (bool, Duration),
        say: &dyn Fn(&str),
    ) -> Result<(), Failure> {
        let name = twin_core::name::TwinName::parse(name)?.as_str().to_owned();
        if bare {
            return self.image_install_linux_bare(&name, how, say).map(drop);
        }
        if self.store.images().join(&name).exists() {
            return Err(Failure::new(Code::Exists, format!("image {name} exists")));
        }
        let into = format!("{name}-bare");
        if !self.store.images().join(&into).exists() {
            self.image_install_linux_bare(&into, how, say)?;
        }
        self.image_prepare_linux(&name, &into, timeout, &mut |l| say(l))
            .map_err(|e| {
                Failure::new(
                    e.code,
                    format!(
                        "{}; the bare image stays as {into}: `twin image prepare {name} --from {into}`",
                        e.message
                    ),
                )
            })?;
        self.image_remove(&into)
    }

    /// Prepares image `name` from the bare image `from`, as its guest OS needs (T43, T54).
    ///
    /// # Errors
    /// `not_found`, then the OS's prepare's failure.
    pub fn image_prepare_any(
        &mut self,
        name: &str,
        from: &str,
        how: &Prepare,
        say: &mut dyn FnMut(&str),
    ) -> Result<(), Failure> {
        let source = vm_store::read(&self.store.images().join(from))?;
        match source.platform {
            Platform::Mac { .. } => self.image_prepare(name, from, how, say),
            Platform::Linux => self.image_prepare_linux(name, from, how.timeout, say),
        }
    }

    /// Makes twin `name` from `from`, or, when none is named, from the image `os` defaults to
    /// (`usage` when neither is named); answers the twin and what it was made from. A Linux
    /// image is made first, as `linux` says, when there is none (`say` hears it).
    ///
    /// # Errors
    /// `usage` when `from` is of another OS than `os`, `not_found` for no macOS image, then as
    /// `create`.
    pub fn create_for(
        &mut self,
        name: &str,
        (from, os): (Option<&str>, Option<Os>),
        size: Size,
        linux: &LinuxInstall,
        say: &dyn Fn(&str),
    ) -> Result<(Record, String), Failure> {
        if os == Some(Os::Android) || from.is_some_and(|f| self.is_android_twin(f)) {
            return self.create_android(name, from);
        }
        if os == Some(Os::Ios) {
            return self.create_ios(name, from);
        }
        let from = match (from, os) {
            (Some(f), _) => f.to_owned(),
            (None, Some(os)) => self.image_for(os, linux, say)?,
            (None, None) => {
                return Err(Failure::usage(
                    "create needs --from <image|twin|tart-vm-folder> or --os macos|linux",
                ));
            }
        };
        let rec = self.create(name, &from, size)?;
        if let Some(want) = os.filter(|&o| o != rec.os) {
            let _ = self.remove(name);
            return Err(Failure::usage(format!(
                "{from} is a {} image, not {}",
                rec.os.as_str(),
                want.as_str()
            )));
        }
        Ok((rec, from))
    }

    fn image_for(
        &mut self,
        os: Os,
        linux: &LinuxInstall,
        say: &dyn Fn(&str),
    ) -> Result<String, Failure> {
        if let Some(image) = self.default_image(os) {
            return Ok(image);
        }
        match os {
            Os::Linux => {
                say(&format!(
                    "no Linux image yet: making {LINUX_IMAGE} (Ubuntu with a desktop, about two minutes, once)"
                ));
                self.image_install_linux(LINUX_IMAGE, linux, (false, LINUX_TIMEOUT), say)?;
                Ok(LINUX_IMAGE.to_owned())
            }
            Os::Macos => Err(Failure::new(
                Code::NotFound,
                "no macOS image yet: `twin image install tahoe` makes one (about 30 minutes, once)",
            )),
            Os::Android => Err(Failure::new(
                Code::Unsupported,
                "an Android twin is made from an Android Virtual Device, not an image",
            )),
            Os::Ios => Err(Failure::new(
                Code::Unsupported,
                "an iOS twin is a new iOS Simulator device, not an image",
            )),
        }
    }
}
