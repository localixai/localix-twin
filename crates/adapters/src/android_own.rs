//! The Android SDK twin brings when the person has none (docs/CONTRACT.md T69), in `android/` of the
//! home: Google's packages unpacked where the emulator looks for them, each with a list of its files
//! so one that lost some is found and brought again, the phone made from them, and which terms the
//! person accepted. An update of the person's own SDK never meets it.

use crate::android_sdk;
use crate::download::{Heard, Pinned};
use crate::image_making::{Hold, io};
use crate::restore_cache::{LOCK, beside};
use crate::store::write_atomic;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use twin_core::android_packages::{
    ACCEPTED, EMULATOR, PHONE, PLATFORM_TOOLS, Package, SYSTEM, phone_config, phone_ini,
};
use twin_core::code::{Code, Failure};

/// In a package's folder: its files, `<bytes> <path>` a line. Written before the folder is put in
/// place, so a package that has it was unpacked to its end.
const LIST: &str = "localix-twin.files";
/// After a package's file name, the folder it is unpacked in.
pub(crate) const UNPACKING: &str = ".unpacking";
/// Which terms were accepted, in `android/`.
const TERMS: &str = "accepted";

/// twin's own SDK in one home.
pub(crate) struct AndroidOwn {
    sdk: PathBuf,
    avds: PathBuf,
    terms: PathBuf,
    cache: PathBuf,
}

/// Every file in `dir`, as [`LIST`] has them, sorted.
fn listed(dir: &Path) -> Result<String, Failure> {
    let (mut found, mut left) = (Vec::new(), vec![dir.to_owned()]);
    while let Some(at) = left.pop() {
        for entry in fs::read_dir(&at).map_err(|e| io("cannot read", &at, &e))? {
            let entry = entry.map_err(|e| io("cannot read", &at, &e))?;
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).map_err(|e| io("cannot read", &path, &e))?;
            if meta.is_dir() {
                left.push(path);
            } else if let Ok(name) = path.strip_prefix(dir) {
                found.push(format!("{} {}\n", meta.len(), name.display()));
            }
        }
    }
    found.sort();
    Ok(found.concat())
}

/// Whether every file [`LIST`] names is in `dir`, at its length.
fn is_whole(dir: &Path) -> bool {
    let Ok(list) = fs::read_to_string(dir.join(LIST)) else {
        return false;
    };
    let there = |line: &str| {
        line.split_once(' ').is_some_and(|(bytes, name)| {
            fs::symlink_metadata(dir.join(name)).is_ok_and(|at| bytes.parse() == Ok(at.len()))
        })
    };
    !list.is_empty() && list.lines().all(there)
}

const fn pinned(p: &Package) -> Pinned<'static> {
    Pinned {
        url: p.url,
        sha256: p.sha256,
        size: p.size,
    }
}

impl AndroidOwn {
    /// The one in the home `home`.
    pub(crate) fn new(home: &Path) -> Self {
        Self {
            sdk: android_sdk::own(home),
            avds: android_sdk::own_avds(home),
            terms: home.join("android").join(TERMS),
            cache: home.join("cache/android"),
        }
    }

    /// The folder its downloads come to.
    pub(crate) fn cache(&self) -> &Path {
        &self.cache
    }

    /// Whether `p` is unpacked and has every file it came with.
    pub(crate) fn has(&self, p: &Package) -> bool {
        is_whole(&self.sdk.join(p.at))
    }

    /// The bytes of `p`'s download that are here.
    pub(crate) fn here(&self, p: &Package) -> u64 {
        if self.has(p) {
            p.size
        } else {
            pinned(p).here(&self.cache.join(p.file))
        }
    }

    /// Whether the phone twins are made from is there.
    pub(crate) fn has_phone(&self) -> bool {
        self.avds.join(format!("{PHONE}.ini")).is_file()
            && self.avds.join(format!("{PHONE}.avd/config.ini")).is_file()
    }

    /// Whether a twin can be made and run with nothing more to bring.
    pub(crate) fn is_ready(&self) -> bool {
        self.has_phone()
            && [EMULATOR, PLATFORM_TOOLS, SYSTEM]
                .iter()
                .all(|p| self.has(p))
    }

    /// Whether the person accepted these very terms before.
    pub(crate) fn accepted(&self) -> bool {
        fs::read_to_string(&self.terms).is_ok_and(|said| said == ACCEPTED)
    }

    /// Keeps that the person accepted the terms.
    pub(crate) fn accept(&self) -> Result<(), Failure> {
        let dir = self.terms.parent().unwrap_or(&self.terms);
        fs::create_dir_all(dir).map_err(|e| io("cannot make", dir, &e))?;
        write_atomic(&self.terms, ACCEPTED.as_bytes())
    }

    /// One bringing of packages at a time.
    pub(crate) fn hold(&self, say: &mut dyn FnMut(&str)) -> Result<Hold, Failure> {
        fs::create_dir_all(&self.cache).map_err(|e| io("cannot make", &self.cache, &e))?;
        let busy = "another command brings Android: waiting for it";
        Hold::take(&self.cache, LOCK, busy, say)
    }

    /// Brings `p` unless it is whole: its zip into the cache, checked, unpacked beside it and put in
    /// place, `say` hearing what is done with it. The zip goes then.
    pub(crate) fn bring(
        &self,
        p: &Package,
        hold: &Hold,
        say: &dyn Fn(&str),
        heard: Heard<'_>,
    ) -> Result<(), Failure> {
        if self.has(p) {
            return Ok(());
        }
        let (zip, to) = (self.cache.join(p.file), self.sdk.join(p.at));
        pinned(p).get(&zip, hold, heard)?;
        say("unpacking it");
        let tmp = beside(&zip, UNPACKING);
        if tmp.exists() {
            fs::remove_dir_all(&tmp).map_err(|e| io("cannot remove", &tmp, &e))?;
        }
        unpack(&zip, &tmp, hold)?;
        let made = tmp.join(p.inside);
        let list = listed(&made)?;
        write_atomic(&made.join(LIST), list.as_bytes())?;
        // The emulator takes a folder for an SDK only with these two in it.
        for dir in [self.sdk.join("platforms"), to.clone()] {
            fs::create_dir_all(&dir).map_err(|e| io("cannot make", &dir, &e))?;
        }
        fs::remove_dir_all(&to).map_err(|e| io("cannot remove", &to, &e))?;
        fs::rename(&made, &to).map_err(|e| io("cannot put in place", &to, &e))?;
        // What is left of it takes room and serves nothing: `twin prune` names what stays.
        let _ = fs::remove_dir_all(&tmp);
        let _ = fs::remove_file(&zip);
        Ok(())
    }

    /// Makes the phone twins are made from.
    pub(crate) fn make_phone(&self) -> Result<(), Failure> {
        let avd = self.avds.join(format!("{PHONE}.avd"));
        if avd.exists() {
            fs::remove_dir_all(&avd).map_err(|e| io("cannot remove", &avd, &e))?;
        }
        fs::create_dir_all(&avd).map_err(|e| io("cannot make", &avd, &e))?;
        write_atomic(&avd.join("config.ini"), phone_config().as_bytes())?;
        let ini = phone_ini(&avd.to_string_lossy());
        write_atomic(&self.avds.join(format!("{PHONE}.ini")), ini.as_bytes())
    }
}

/// Unpacks `zip` into the new folder `to`; the program has `hold` too, so one that outlives this
/// process keeps the next from the same folder until it has ended.
fn unpack(zip: &Path, to: &Path, hold: &Hold) -> Result<(), Failure> {
    fs::create_dir_all(to).map_err(|e| io("cannot make", to, &e))?;
    let out = Command::new("/usr/bin/ditto")
        .args(["-x", "-k"])
        .args([zip, to])
        .stdin(hold.share()?)
        .stdout(Stdio::null())
        .output()
        .map_err(|e| io("cannot run ditto for", zip, &e))?;
    if out.status.success() {
        return Ok(());
    }
    let why = String::from_utf8_lossy(&out.stderr);
    Err(Failure::new(
        Code::Engine,
        format!("cannot unpack {}: {}", zip.display(), why.trim()),
    ))
}

#[cfg(test)]
#[cfg(target_os = "macos")]
#[path = "android_own_tests.rs"]
mod tests;
