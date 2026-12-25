//! One making of an image at a time (docs/CONTRACT.md T12): whoever makes image `name` holds
//! `images/.lock-<name>` from its first step to its last, by a lock that ends with its process.
//! What stands with that lock free is left by a making that was cut, and goes at the next one: the
//! folder an image grows in, the twin it was prepared or warmed in (its machine may still run) and
//! the bare image made on the way to one that is there. A twin or a bare image made on the way
//! carries a mark, so one a person made under such a name is never taken for a leftover, and
//! neither is a bare image a person took as a source (`image_bare`).

use crate::run_lock;
use crate::twins::Twins;
use crate::vm_disk_left;
use crate::vm_store::{DISK, VM_JSON};
use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use twin_core::bundle::Size;
use twin_core::code::{Code, Failure};
use twin_core::name::TwinName;

pub(crate) const LOCK: &str = ".lock-";
/// In the folder of a twin or an image that is only on the way to another image.
pub(crate) const MARK: &str = "on-the-way";
/// Before an image's name, the folder an install grows in until it is put in place.
const INSTALLING: &str = ".installing-";
/// The folders an image grows in: an install's, a clone's (`vm_store::make`).
pub(crate) const GROWING: [&str; 2] = [INSTALLING, ".making-"];

/// What a twin on the way to an image is for; its name is the image's with this after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// A bare image made ready (T43, T54).
    Prepare,
    /// A ready image given its warm start (T65).
    Warm,
}

impl Step {
    fn twin(self, image: &str) -> String {
        match self {
            Self::Prepare => format!("{image}-prepare"),
            Self::Warm => format!("{image}-warm"),
        }
    }
}

pub(crate) fn io(what: &str, path: &Path, e: &std::io::Error) -> Failure {
    Failure::new(Code::Engine, format!("{what} {}: {e}", path.display()))
}

/// Marks the twin or image in `dir` as made on the way to an image; `made_from` is what to know
/// about it when an install goes on from it (`image_bare`).
pub(crate) fn mark(dir: &Path, made_from: &str) -> Result<(), Failure> {
    let path = dir.join(MARK);
    fs::write(&path, made_from).map_err(|e| io("cannot write", &path, &e))
}

/// A lock on a file, held until dropped.
#[derive(Debug)]
pub(crate) struct Hold(File);

impl Hold {
    /// Holds `dir`'s lock `name`; none when somebody else does.
    pub(crate) fn try_take(dir: &Path, name: &str) -> Result<Option<Self>, Failure> {
        let f = run_lock::file(dir, name)?;
        match f.try_lock() {
            Ok(()) => Ok(Some(Self(f))),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(e)) => Err(io("cannot lock", &dir.join(name), &e)),
        }
    }

    /// Holds `dir`'s lock `name`, waiting for whoever has it once `say` heard `busy`.
    pub(crate) fn take(
        dir: &Path,
        name: &str,
        busy: &str,
        say: &mut dyn FnMut(&str),
    ) -> Result<Self, Failure> {
        if let Some(hold) = Self::try_take(dir, name)? {
            return Ok(hold);
        }
        say(busy);
        let f = run_lock::file(dir, name)?;
        f.lock()
            .map_err(|e| io("cannot lock", &dir.join(name), &e))?;
        Ok(Self(f))
    }

    /// The lock as a program's standard input: should this process be killed, the lock stays held
    /// until that program has ended too.
    pub(crate) fn share(&self) -> Result<Stdio, Failure> {
        self.0
            .try_clone()
            .map(Stdio::from)
            .map_err(|e| Failure::new(Code::Engine, format!("cannot share the lock: {e}")))
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        // Said, not left to the close: a program another thread is starting has a copy of the
        // descriptor for an instant, and would hold the lock with it.
        let _ = self.0.unlock();
    }
}

impl Twins {
    /// Holds the making of `image`, once whoever makes it now is done, and clears what makings
    /// that were cut left: this image's, and any other's that nobody makes now.
    ///
    /// # Errors
    /// `invalid_name`, `engine` when a lock cannot be had or a leftover does not go.
    pub(crate) fn making(
        &mut self,
        image: &str,
        say: &mut dyn FnMut(&str),
    ) -> Result<Hold, Failure> {
        let name = TwinName::parse(image)?;
        self.store.make_home()?;
        let images = self.store.images();
        fs::create_dir_all(&images).map_err(|e| io("cannot make", &images, &e))?;
        let hold = Hold::take(
            &images,
            &format!("{LOCK}{name}"),
            &format!("image {name} is being made by another command: waiting for it"),
            say,
        )?;
        self.clear(&name, say)?;
        self.sweep(say);
        Ok(hold)
    }

    /// As `making`, for an image that is not there yet; answers its folder too.
    ///
    /// # Errors
    /// `exists`, at once or after the wait, then as `making`.
    pub(crate) fn making_new(
        &mut self,
        image: &str,
        say: &mut dyn FnMut(&str),
    ) -> Result<(Hold, PathBuf), Failure> {
        let to = self.store.images().join(TwinName::parse(image)?.as_str());
        let there = || Failure::new(Code::Exists, format!("image {image} exists"));
        if to.exists() {
            // Its making may have been cut after the image was in place, at its warm start.
            self.sweep(say);
            return Err(there());
        }
        let hold = self.making(image, say)?;
        if to.exists() {
            return Err(there());
        }
        Ok((hold, to))
    }

    /// Clears the leftovers of every image that nobody makes now. What does not go stays for its
    /// own image's next making to say.
    fn sweep(&mut self, say: &mut dyn FnMut(&str)) {
        let images = self.store.images();
        let locks = fs::read_dir(&images).into_iter().flatten().flatten();
        for lock in locks.filter_map(|e| e.file_name().into_string().ok()) {
            let Some(Ok(image)) = lock.strip_prefix(LOCK).map(TwinName::parse) else {
                continue;
            };
            if let Ok(Some(_hold)) = Hold::try_take(&images, &lock) {
                let _ = self.clear(&image, say);
            }
        }
    }

    /// Removes what a cut making of `image` left; its lock is held here.
    fn clear(&mut self, image: &TwinName, say: &mut dyn FnMut(&str)) -> Result<(), Failure> {
        let images = self.store.images();
        for growing in GROWING {
            let dir = images.join(format!("{growing}{image}"));
            if dir.is_dir() {
                say(&format!("removing {}, left half made", dir.display()));
                fs::remove_dir_all(&dir).map_err(|e| io("cannot remove", &dir, &e))?;
            }
        }
        for step in [Step::Prepare, Step::Warm] {
            let Ok(twin) = TwinName::parse(&step.twin(image.as_str())) else {
                continue;
            };
            let dir = self.store.dir(&twin);
            if dir.join(MARK).is_file() {
                say(&format!(
                    "removing the twin {twin}, left by a making of image {image} that was cut"
                ));
                vm_disk_left::let_go(&dir.join("vm").join(DISK))?;
                self.remove(twin.as_str())?;
            }
        }
        let bare = images.join(format!("{image}-bare"));
        if bare.join(MARK).is_file() && images.join(image.as_str()).join(VM_JSON).is_file() {
            say(&format!("removing image {image}-bare: {image} is ready"));
            fs::remove_dir_all(&bare).map_err(|e| io("cannot remove", &bare, &e))?;
        }
        Ok(())
    }

    /// Fills the new image in `to`, whose making is held here: `fill` writes it into a folder that
    /// is renamed into place once whole, marked with what `on_the_way` says when the image is only on
    /// the way to another.
    ///
    /// # Errors
    /// `fill`'s, or `engine`; nothing is left then.
    pub(crate) fn grow(
        &self,
        to: &Path,
        on_the_way: Option<&str>,
        fill: impl FnOnce(&Path) -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        let leaf = to.file_name().unwrap_or_default().to_string_lossy();
        let tmp = self.store.images().join(format!("{INSTALLING}{leaf}"));
        let made = fs::create_dir_all(&tmp)
            .map_err(|e| io("cannot make", &tmp, &e))
            .and_then(|()| on_the_way.map_or(Ok(()), |from| mark(&tmp, from)))
            .and_then(|()| fill(&tmp))
            .and_then(|()| fs::rename(&tmp, to).map_err(|e| io("cannot put in place", to, &e)));
        if made.is_err() {
            let _ = fs::remove_dir_all(&tmp);
        }
        made
    }

    /// Makes the twin that `step` of making `image` works in, from `from`; answers its name.
    ///
    /// # Errors
    /// `exists` when a person has a twin of that name, then as `create`.
    pub(crate) fn create_work(
        &mut self,
        (image, step): (&str, Step),
        from: &str,
        size: Size,
    ) -> Result<String, Failure> {
        let work = step.twin(image);
        self.create_marked(&work, from, size, true).map_err(|e| {
            if e.code == Code::Exists {
                Failure::new(
                    e.code,
                    format!(
                        "{}, and image {image} is made in a twin of that name: `twin rm {work}` \
                         if you do not need it, or give the image another name",
                        e.message
                    ),
                )
            } else {
                e
            }
        })?;
        Ok(work)
    }
}

// What they run is the Mac's own.
#[cfg(test)]
#[cfg(target_os = "macos")]
#[path = "image_making_tests.rs"]
mod tests;
