//! A macOS image's warm start (docs/CONTRACT.md T65): beside its cold disk an image may keep the
//! same machine once booted, its desktop drawn and saved as it ran, in `warm/`. The first `up` of
//! a twin made from it at the image's own size takes that saved machine and resumes it, in about
//! 3 s where a boot takes 16 to 20.
//!
//! The framework restores a saved machine only with the network address it was saved with. So one
//! machine at a time runs with an image's warm address: a second twin started meanwhile boots, with
//! its own; and a twin that started warm takes its own address back at its next boot.

use crate::vm_store::{self, AUX, DISK, STATE, VM_JSON};
use crate::vz_engine::APPROVED;
use std::fs;
use std::path::{Path, PathBuf};
use twin_core::bundle::Bundle;
use twin_core::code::{Code, Failure};

/// The image's folder of the machine saved as it ran.
const WARM: &str = "warm";
/// In a twin's bundle, until its first start: the image to start warm from, one line.
const OFFER: &str = "warm-from";
/// In a twin's bundle, while it runs under the image's warm address: its own, one line.
const OWN: &str = "own-mac";
/// Held while a start decides whether an address is free and until its machine runs.
const LOCK: &str = "warm.lock";

fn io(what: &str, path: &Path, e: &std::io::Error) -> Failure {
    Failure::new(Code::Engine, format!("{what} {}: {e}", path.display()))
}

/// Whether the image in `dir` starts its twins warm.
#[must_use]
pub fn is_warm(dir: &Path) -> bool {
    dir.join(WARM).join(STATE).is_file()
}

/// Keeps the suspended machine in `vm` as the warm start of the image in `image`, replacing the
/// one it had.
///
/// # Errors
/// `engine` when the machine is not suspended or cannot be cloned.
pub fn keep(image: &Path, vm: &Path) -> Result<(), Failure> {
    let bundle = vm_store::read(vm)?;
    let new = image.join("warm-new");
    let _ = fs::remove_dir_all(&new);
    let files: Vec<(PathBuf, &str)> = [DISK, AUX, STATE, APPROVED]
        .into_iter()
        .map(|f| (vm.join(f), f))
        .collect();
    vm_store::make(&new, &bundle, &files)?;
    let to = image.join(WARM);
    let _ = fs::remove_dir_all(&to);
    fs::rename(&new, &to).map_err(|e| io("cannot put in place", &to, &e))
}

/// Notes in the new twin's bundle `vm` that its first start may be warm: the image in `image` has
/// one, and the twin's machine is of the same size.
///
/// # Errors
/// `engine` when the note cannot be written.
pub fn offer(image: &Path, vm: &Path, made: &Bundle) -> Result<(), Failure> {
    if !is_warm(image) {
        return Ok(());
    }
    let warm = vm_store::read(&image.join(WARM))?;
    if warm.with_mac(made.mac.clone()) != *made {
        return Ok(());
    }
    let note = vm.join(OFFER);
    fs::write(&note, format!("{}\n", image.display())).map_err(|e| io("cannot write", &note, &e))
}

/// Whether a running machine under `twins`, other than `vm`, has the network address `mac`.
fn taken(twins: &Path, vm: &Path, mac: &str) -> Option<String> {
    fs::read_dir(twins).ok()?.flatten().find_map(|e| {
        let other = e.path().join("vm");
        (other != vm
            && vm_store::held(&other)
            && vm_store::read(&other).is_ok_and(|b| b.mac == mac))
        .then(|| e.file_name().to_string_lossy().into_owned())
    })
}

/// Before a start of the stopped machine in `vm`, a twin of the folder `twins`: takes the image's
/// warm machine when this is the first start and `warm` allows it (a plain `up`), and refuses to
/// resume a saved machine whose address another one runs with. What it returns is held until the
/// machine runs, so two starts never take one address.
///
/// # Errors
/// `engine` when a file cannot be written, or the address of a suspended machine is in use.
pub fn before_start(twins: &Path, vm: &Path, warm: bool) -> Result<Option<fs::File>, Failure> {
    let note = vm.join(OFFER);
    let image = fs::read_to_string(&note).ok();
    if image.is_none() && !(warm && vm.join(STATE).is_file()) {
        return Ok(None);
    }
    let path = twins.with_file_name(LOCK);
    let lock = fs::File::create(&path).map_err(|e| io("cannot make", &path, &e))?;
    lock.lock().map_err(|e| io("cannot lock", &path, &e))?;
    if let Some(image) = image {
        // Whatever this start is, the disk moves on: only a first start can be warm.
        fs::remove_file(&note).map_err(|e| io("cannot remove", &note, &e))?;
        // A locked Mac restores nothing: the twin boots instead of trying.
        if warm && !twin_vz::screen_locked() {
            take(twins, vm, &Path::new(image.trim()).join(WARM))?;
        }
    } else if let Some(other) = taken(twins, vm, &vm_store::read(vm)?.mac) {
        return Err(Failure::new(
            Code::Engine,
            format!(
                "the saved state has the network address {other} runs with (both started from one \
                 image): stop {other} first, or start afresh with --fresh"
            ),
        ));
    }
    Ok(Some(lock))
}

/// Puts the warm machine in `from` in the place of the never started one in `vm`; leaves `vm` as
/// it is when the image has none any more or its address is in use.
fn take(twins: &Path, vm: &Path, from: &Path) -> Result<(), Failure> {
    let Ok(warm) = vm_store::read(from) else {
        return Ok(());
    };
    if taken(twins, vm, &warm.mac).is_some() {
        return Ok(());
    }
    let own = vm_store::read(vm)?.mac;
    // The saved state comes last: without it the bundle boots, whatever else is in place.
    for f in [DISK, AUX, APPROVED, STATE] {
        let (src, new) = (from.join(f), vm.join(format!("{f}.new")));
        fs::copy(&src, &new).map_err(|e| io("cannot clone", &src, &e))?;
        if f == STATE {
            crate::store::write_atomic(&vm.join(OWN), own.as_bytes())?;
            crate::store::write_atomic(&vm.join(VM_JSON), warm.to_json().as_bytes())?;
        }
        fs::rename(&new, vm.join(f)).map_err(|e| io("cannot put in place", &new, &e))?;
    }
    Ok(())
}

/// Before the machine in `vm` boots: its own network address back, if it had the image's.
///
/// # Errors
/// `engine` when the bundle cannot be written.
pub fn own_address(vm: &Path) -> Result<(), Failure> {
    let note = vm.join(OWN);
    let Ok(own) = fs::read_to_string(&note) else {
        return Ok(());
    };
    let bundle = vm_store::read(vm)?.with_mac(own.trim().to_owned());
    crate::store::write_atomic(&vm.join(VM_JSON), bundle.to_json().as_bytes())?;
    fs::remove_file(&note).map_err(|e| io("cannot remove", &note, &e))
}

#[cfg(test)]
#[path = "vz_warm_tests.rs"]
mod tests;
