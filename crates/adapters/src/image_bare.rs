//! The bare image `<name>-bare` an install makes on the way to the ready image `<name>`
//! (docs/CONTRACT.md T12, T54): the next install goes on from one that stayed, if it is what that
//! install was asked for, and it goes once the ready image is made. One a person made, or named
//! as the source of another image, is theirs and stays.

use crate::image_making::{MARK, io};
use crate::twins::Twins;
use crate::vm_store::{self, DISK};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use twin_core::bundle::Bundle;
use twin_core::code::{Code, Failure};
use twin_core::record::Os;

/// What a person asked of an install that a bare image has from its making and keeps. `None` is
/// what they left to the install.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Asked<'a> {
    /// The disk's size in GiB.
    pub(crate) disk_gib: Option<u64>,
    /// The restore image it is installed from.
    pub(crate) ipsw: Option<&'a Path>,
}

/// The restore image `ipsw` as a bare image's mark names it.
pub(crate) fn named(ipsw: &Path) -> String {
    std::path::absolute(ipsw)
        .unwrap_or_else(|_| ipsw.to_owned())
        .to_string_lossy()
        .into_owned()
}

impl Asked<'_> {
    /// How the bare image in `dir` is not what was asked for, and the option that asked.
    fn missed(self, dir: &Path) -> Result<Option<(String, &'static str)>, Failure> {
        if let Some(gib) = self.disk_gib {
            let disk = dir.join(DISK);
            let len = fs::metadata(&disk)
                .map_err(|e| io("cannot read", &disk, &e))?
                .len();
            if len != gib.saturating_mul(1 << 30) {
                return Ok(Some((format!("its disk is not {gib} GiB"), "--disk")));
            }
        }
        if let Some(ipsw) = self.ipsw.map(named)
            && fs::read_to_string(dir.join(MARK)).ok().as_ref() != Some(&ipsw)
        {
            return Ok(Some((
                format!("it is not known to be installed from {ipsw}"),
                "--ipsw",
            )));
        }
        Ok(None)
    }
}

/// Leaves the image in `dir` to the person who named it as a source: it is on the way to no other
/// image from now on, so no making removes it.
///
/// # Errors
/// `engine` when its mark does not go.
pub(crate) fn keep_source(dir: &Path) -> Result<(), Failure> {
    let mark = dir.join(MARK);
    match fs::remove_file(&mark) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(io("cannot remove", &mark, &e)),
        _ => Ok(()),
    }
}

impl Twins {
    /// The bare image `<image>-bare` to go on from, when an earlier install left one.
    ///
    /// # Errors
    /// `exists` for one of another OS or one that is not what was `asked` for, `engine` for one
    /// that cannot be read.
    pub(crate) fn bare_left(
        &self,
        image: &str,
        os: Os,
        asked: Asked<'_>,
        say: &mut dyn FnMut(&str),
    ) -> Result<Option<Bundle>, Failure> {
        let bare = format!("{image}-bare");
        let dir = self.store.images().join(&bare);
        if !dir.exists() {
            return Ok(None);
        }
        let bundle = vm_store::read(&dir)?;
        if bundle.os() != os {
            return Err(Failure::new(
                Code::Exists,
                format!(
                    "image {bare} exists and is a {} one: give the new image another name",
                    bundle.os().as_str()
                ),
            ));
        }
        if let Some((why, flag)) = asked.missed(&dir)? {
            return Err(Failure::new(
                Code::Exists,
                format!(
                    "image {bare} exists and {why}: `twin image rm {bare}` to install anew, or \
                     leave {flag} out to go on from it"
                ),
            ));
        }
        say(&format!("going on from {bare}, installed before"));
        Ok(Some(bundle))
    }

    /// Ends an install through `<image>-bare`: once `image` was `made`, the bare one goes, unless
    /// it is a person's own; when it was not, the failure says how to go on from it.
    ///
    /// # Errors
    /// `made`'s, or `engine` when the bare image does not go.
    pub(crate) fn end_bare(
        &self,
        image: &str,
        made: Result<(), Failure>,
        say: &mut dyn FnMut(&str),
    ) -> Result<(), Failure> {
        let bare = format!("{image}-bare");
        made.map_err(|e| {
            Failure::new(
                e.code,
                format!(
                    "{}; the bare image stays as {bare}: `twin image prepare {image} --from {bare}`",
                    e.message
                ),
            )
        })?;
        if self.store.images().join(&bare).join(MARK).is_file() {
            return self.image_remove(&bare);
        }
        say(&format!(
            "image {bare} was there before and stays: `twin image rm {bare}` removes it"
        ));
        Ok(())
    }
}
