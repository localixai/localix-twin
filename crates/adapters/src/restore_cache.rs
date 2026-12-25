//! Apple's restore images in the cache (docs/CONTRACT.md T12), about 18 GB each. One install at a
//! time has them, by a lock on their folder. An image downloaded for one install alone carries a
//! mark beside it (`<build>.ipsw.once`): it goes when that install ends, or, when that one was
//! cut, before the next download. One without the mark is a person's (`--keep-ipsw`) and is never
//! removed here; nor is one whose mark does not say this `twin` downloaded it to its end, as a
//! `twin` up to 0.2.3 may have finished our cut download and kept it, knowing no marks.

use crate::image_making::Hold;
use crate::twins_install::download;
use std::fs;
use std::path::{Path, PathBuf};
use twin_core::code::{Code, Failure};

pub(crate) const LOCK: &str = ".lock";
pub(crate) const ONCE: &str = ".once";
pub(crate) const PART: &str = ".part";
/// What a mark says once the download it stands beside is whole.
pub(crate) const WHOLE: &str = "whole";

/// A restore image in the cache, this install's until dropped.
pub(crate) struct Cached {
    file: PathBuf,
    _hold: Hold,
}

/// `path` with `end` after its whole name.
pub(crate) fn beside(path: &Path, end: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(end);
    PathBuf::from(name)
}

/// `640 MB`, `18.2 GB`.
#[must_use]
pub fn size(bytes: u64) -> String {
    let mb = bytes / 1_000_000;
    if mb < 1000 {
        format!("{mb} MB")
    } else {
        format!("{}.{} GB", mb / 1000, mb % 1000 / 100)
    }
}

/// A file's path and size, for a person: what takes the disk, and where.
pub(crate) fn sized(path: &Path) -> Option<String> {
    let bytes = fs::metadata(path).ok()?.len();
    Some(format!("{} ({})", path.display(), size(bytes)))
}

/// Whether the restore image `file` was downloaded here, to its end, for one install alone.
pub(crate) fn is_ours(file: &Path) -> bool {
    fs::read_to_string(beside(file, ONCE)).is_ok_and(|said| said == WHOLE)
}

/// Removes the restore image `file`, whole or part, that a mark says is ours, and then the mark.
fn remove(file: &Path, say: &dyn Fn(&str)) {
    let whole = is_ours(file).then(|| file.to_owned());
    for f in whole.into_iter().chain([beside(file, PART)]) {
        let what = sized(&f);
        if let (Some(what), Ok(())) = (what, fs::remove_file(&f)) {
            say(&format!("removed the downloaded restore image {what}"));
        }
    }
    if !file.exists() && !beside(file, PART).exists() {
        let _ = fs::remove_file(beside(file, ONCE));
    }
}

/// Removes the marks in `dir` whose restore image is gone, whole and part.
pub(crate) fn forget_marks(dir: &Path) {
    for file in left(dir, Path::new("")) {
        if !file.exists() && !beside(&file, PART).exists() {
            let _ = fs::remove_file(beside(&file, ONCE));
        }
    }
}

/// The restore images in `dir` whose install was cut, other than `file`.
fn left(dir: &Path, file: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            Some(dir.join(name.strip_suffix(ONCE)?))
        })
        .filter(|f| f != file)
        .collect()
}

/// The restore image of `build` in the cache folder `dir`, got from `url` unless it is there; with
/// `keep` it stays there after the install.
///
/// # Errors
/// `engine` when the folder, the lock or the download fails.
pub(crate) fn fetch(
    dir: &Path,
    (build, url): (&str, &str),
    keep: bool,
    say: &dyn Fn(&str),
) -> Result<Cached, Failure> {
    let failed = |e: std::io::Error| {
        Failure::new(
            Code::Engine,
            format!("cannot write the cache {}: {e}", dir.display()),
        )
    };
    fs::create_dir_all(dir).map_err(failed)?;
    let hold = Hold::take(
        dir,
        LOCK,
        "another macOS install has the cache: waiting for it",
        &mut |l| say(l),
    )?;
    let file = dir.join(format!("{build}.ipsw"));
    let once = beside(&file, ONCE);
    if keep && once.exists() {
        fs::remove_file(&once).map_err(failed)?;
    }
    if !file.is_file() {
        for old in left(dir, &file) {
            remove(&old, say);
        }
        if !keep {
            fs::write(&once, "").map_err(failed)?;
        }
        download(url, &file, &hold, say)?;
        if !keep {
            fs::write(&once, WHOLE).map_err(failed)?;
        }
    }
    Ok(Cached { file, _hold: hold })
}

impl Cached {
    /// Where the image is.
    pub(crate) fn path(&self) -> &Path {
        &self.file
    }

    /// The image is installed: a download for this install alone goes.
    pub(crate) fn installed(&self, say: &dyn Fn(&str)) {
        if is_ours(&self.file) {
            remove(&self.file, say);
        } else if let Some(what) = sized(&self.file) {
            say(&format!("the restore image stays in the cache: {what}"));
        }
    }

    /// The image cannot be read (`why`), and would fail every later install: a download of ours
    /// goes, and a kept one is named.
    pub(crate) fn unreadable(&self, why: &str, say: &dyn Fn(&str)) -> Failure {
        let next = if is_ours(&self.file) {
            remove(&self.file, say);
            "run again to download it again".to_owned()
        } else {
            format!(
                "remove {} and run again to download it again",
                self.file.display()
            )
        };
        Failure::new(Code::Engine, format!("{why}; {next}"))
    }

    /// `e` with what stays on the disk after it.
    pub(crate) fn stays(&self, e: Failure) -> Failure {
        match sized(&self.file) {
            Some(what) => Failure::new(
                e.code,
                format!(
                    "{}; the restore image stays for the next try: {what}",
                    e.message
                ),
            ),
            None => e,
        }
    }
}

#[cfg(test)]
#[path = "restore_cache_tests.rs"]
mod tests;
