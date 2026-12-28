//! What installs cut on the way leave on the disk (docs/CONTRACT.md T66): downloads of a restore
//! or cloud image or of Android's packages, and the folders an image grows in. A twin, an image and a restore image a
//! person kept are never among them. What an install that runs now writes is told by its lock; a
//! `twin` up to 0.2.3 takes none, so what is changing, open or named by a running program is left
//! alone too.

use crate::android_own::UNPACKING;
use crate::clock;
use crate::image_making::{GROWING, Hold, LOCK as IMAGE_LOCK, io};
use crate::restore_cache::{self, PART, is_ours};
use crate::twins::Twins;
use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use twin_core::code::{Code, Failure};
use twin_core::name::TwinName;

pub use twin_core::units::size;

/// What was written so short a time ago may be written still: between two files, or two tries of
/// a download, a program has none of them open.
const FRESH_S: u64 = 60;

/// Something an interrupted install left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leftover {
    /// The file or folder.
    pub path: PathBuf,
    /// The bytes allocated to it, blocks shared with a clone's source included.
    pub bytes: u64,
}

/// What `twin prune` found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pruned {
    /// What interrupted installs left.
    pub leftovers: Vec<Leftover>,
    /// What looks the same and may be in use now, left alone.
    pub in_use: Vec<PathBuf>,
}

/// `path` and, for a folder, all in it; links are not followed.
fn all_in(path: &Path) -> Vec<PathBuf> {
    let mut all = vec![path.to_owned()];
    if fs::symlink_metadata(path).is_ok_and(|at| at.is_dir()) {
        all.extend(entries(path).iter().flat_map(|e| all_in(e)));
    }
    all
}

/// What the folder `dir` holds, sorted.
fn entries(dir: &Path) -> Vec<PathBuf> {
    let read = fs::read_dir(dir).into_iter().flatten().flatten();
    let mut all: Vec<PathBuf> = read.map(|e| e.path()).collect();
    all.sort();
    all
}

fn leaf(path: &Path) -> &str {
    path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
}

/// What `program` prints, whatever its exit code: `lsof`'s is 1 when it finds nothing.
fn printed(program: &str, args: &[&str], files: &[PathBuf]) -> Result<String, Failure> {
    let out = Command::new(program).args(args).args(files).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .map_err(|e| Failure::new(Code::Engine, format!("cannot run {program}: {e}")))
}

/// Whether a program run as `command` may write or read the leftover named `leaf`: `curl` names
/// its download, open or not; `twin image install` reads a restore image it opens later.
fn names(command: &str, leaf: &str) -> bool {
    let mut words = command.split_whitespace();
    let installs = words.next().is_some_and(|w| w.ends_with("twin"))
        && words.next() == Some("image")
        && words.next() == Some("install");
    command.contains(leaf) || (installs && leaf.ends_with(".ipsw"))
}

/// Whether a program may be using `path`, which holds `all`, now.
fn in_use(path: &Path, all: &[PathBuf]) -> Result<bool, Failure> {
    let since = clock::unix_now().saturating_sub(FRESH_S);
    let fresh = |p: &PathBuf| {
        fs::symlink_metadata(p)
            .is_ok_and(|at| u64::try_from(at.mtime()).is_ok_and(|written| written > since))
    };
    if all.iter().any(fresh) {
        return Ok(true);
    }
    let running = printed("/bin/ps", &["-axww", "-o", "command="], &[])?;
    if running.lines().any(|c| names(c, leaf(path))) {
        return Ok(true);
    }
    Ok(!printed("/usr/sbin/lsof", &["-t", "--"], all)?.is_empty())
}

/// The downloads in a folder of the cache that were cut, the restore images downloaded for one
/// install that did not end, and Android's packages whose unpacking did not (T69).
fn downloads(dir: &Path) -> Vec<PathBuf> {
    let mut all = entries(dir);
    all.retain(|path| {
        let ends = |end: &str| leaf(path).ends_with(end);
        ends(PART) || ends(UNPACKING) || ends(".zip") || (ends(".ipsw") && is_ours(path))
    });
    all
}

/// The folders in `images` that an image grew in, each with the image it was to be.
fn growing(images: &Path) -> Vec<(TwinName, PathBuf)> {
    let mut found = Vec::new();
    for path in entries(images) {
        let grew = GROWING.iter().find_map(|g| leaf(&path).strip_prefix(g));
        let Ok(image) = TwinName::parse(grew.unwrap_or_else(|| leaf(&path))) else {
            continue;
        };
        if grew.is_some() {
            found.push((image, path));
            continue;
        }
        // A warm start being put beside its image (`vz_warm::keep`).
        let halves = ["warm-new", ".making-warm-new"].map(|half| path.join(half));
        found.extend(
            halves
                .into_iter()
                .filter(|half| half.is_dir())
                .map(|half| (image.clone(), half)),
        );
    }
    found
}

impl Pruned {
    /// Takes `path` in, removed too when `remove`, unless a program uses it.
    fn take(&mut self, path: PathBuf, remove: bool) -> Result<(), Failure> {
        let all = all_in(&path);
        if in_use(&path, &all)? {
            self.in_use.push(path);
            return Ok(());
        }
        let blocks = |p: &PathBuf| fs::symlink_metadata(p).map_or(0, |at| at.blocks());
        let blocks = all.iter().map(blocks).fold(0, u64::saturating_add);
        if remove {
            let gone = if path.is_dir() {
                fs::remove_dir_all(&path)
            } else {
                fs::remove_file(&path)
            };
            gone.map_err(|e| io("cannot remove", &path, &e))?;
        }
        self.leftovers.push(Leftover {
            path,
            bytes: blocks.saturating_mul(512),
        });
        Ok(())
    }
}

impl Twins {
    /// What interrupted installs left, removed too when `remove`.
    ///
    /// # Errors
    /// `engine` when a lock cannot be had, whether a leftover is in use cannot be told, or one
    /// does not go.
    pub fn prune(&self, remove: bool) -> Result<Pruned, Failure> {
        let mut found = Pruned::default();
        for cache in ["ipsw", "linux", "android"] {
            let dir = self.store.cache().join(cache);
            let left = downloads(&dir);
            if left.is_empty() {
                continue;
            }
            // Held: nobody downloads into this folder while it is looked at.
            let Some(_hold) = Hold::try_take(&dir, restore_cache::LOCK)? else {
                found.in_use.extend(left);
                continue;
            };
            // Read again: a download may have ended before the lock was had.
            for path in downloads(&dir) {
                found.take(path, remove)?;
            }
            if remove {
                restore_cache::forget_marks(&dir);
            }
        }
        let images = self.store.images();
        for (image, path) in growing(&images) {
            match Hold::try_take(&images, &format!("{IMAGE_LOCK}{image}"))? {
                Some(_hold) if path.exists() => found.take(path, remove)?,
                Some(_) => {}
                None => found.in_use.push(path),
            }
        }
        Ok(found)
    }
}

// What they run is the Mac's own.
#[cfg(test)]
#[cfg(target_os = "macos")]
#[path = "leftovers_tests.rs"]
mod tests;
