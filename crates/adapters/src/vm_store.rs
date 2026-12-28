//! VM bundles on disk (docs/CONTRACT.md T12): a folder of `vm.json`, `disk.img` and `aux.img`, and
//! `run.json` while a runner holds it (`run_lock`). A twin of the `vz` engine keeps its bundle in `vm/` of its
//! folder; images are bundles under `images/`. Bundles are made in a hidden folder and renamed into
//! place, and their files are APFS clones: a clone is instant and shares every block until written.
//! A clone keeps its source's machine identifier (macOS in the guest is bound to it) and gets a new
//! MAC address; clones of one image run side by side.

use crate::run_lock;
use crate::run_version;
use crate::store::{read_private, write_atomic, write_private};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use std::fs;
use std::io::Read;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use twin_core::bundle::{Bundle, Platform, RunRecord, Size};
use twin_core::code::{Code, Failure};

/// The bundle's description.
pub const VM_JSON: &str = "vm.json";
/// The boot disk.
pub const DISK: &str = "disk.img";
/// The auxiliary storage: the Mac's NVRAM, or a Linux guest's EFI variable store.
pub const AUX: &str = "aux.img";
/// The runner's record.
pub const RUN_JSON: &str = "run.json";
/// A suspended machine's saved state.
pub const STATE: &str = "state.vzvmsave";
/// The runner's control socket.
pub const CONTROL: &str = "control.sock";
/// The agent's socket on the host.
pub const AGENT: &str = "agent.sock";
/// The runner's log.
pub const LOG: &str = "run.log";
/// A first boot's seed disk (a Linux guest's cloud-init data), attached read-only while present.
pub const SEED: &str = "seed.iso";
/// The name of the image or twin a twin was made from, one line.
pub const ORIGIN: &str = "origin";

fn io(what: &str, path: &Path, e: &std::io::Error) -> Failure {
    Failure::new(Code::Engine, format!("{what} {}: {e}", path.display()))
}

pub(crate) fn random(n: usize) -> Result<Vec<u8>, Failure> {
    let mut buf = vec![0; n];
    let dev = Path::new("/dev/urandom");
    fs::File::open(dev)
        .and_then(|mut f| f.read_exact(&mut buf))
        .map_err(|e| io("cannot read", dev, &e))?;
    Ok(buf)
}

/// A random, locally administered unicast MAC address.
///
/// # Errors
/// `engine` when the system's randomness cannot be read.
pub fn random_mac() -> Result<String, Failure> {
    let mut b = random(6)?;
    if let Some(first) = b.first_mut() {
        *first = (*first & 0xfc) | 0x02;
    }
    Ok(b.iter()
        .map(|x| format!("{x:02x}"))
        .collect::<Vec<_>>()
        .join(":"))
}

/// A random password of `n` letters and digits (VNC reads the first 8).
///
/// # Errors
/// `engine` when the system's randomness cannot be read.
pub fn random_password(n: usize) -> Result<String, Failure> {
    const ALPHABET: &[u8] = b"abcdefghijkmnopqrstuvwxyz23456789";
    Ok(random(n)?
        .iter()
        .filter_map(|x| ALPHABET.get(usize::from(*x) % ALPHABET.len()))
        .map(|c| char::from(*c))
        .collect())
}

/// Reads a bundle's `vm.json`.
///
/// # Errors
/// `not_found` without one, `engine` for one this version cannot read.
pub fn read(dir: &Path) -> Result<Bundle, Failure> {
    let path = dir.join(VM_JSON);
    let text = fs::read_to_string(&path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            Failure::new(Code::NotFound, format!("no VM bundle in {}", dir.display()))
        } else {
            io("cannot read", &path, &e)
        }
    })?;
    Bundle::from_json(&text)
}

/// Makes a bundle at `dir` from `bundle` and the files `(source, name in the bundle)`, cloned.
///
/// # Errors
/// `exists`, or `engine` when a file cannot be cloned or written.
pub fn make(dir: &Path, bundle: &Bundle, files: &[(PathBuf, &str)]) -> Result<(), Failure> {
    if dir.exists() {
        return Err(Failure::new(
            Code::Exists,
            format!("{} exists", dir.display()),
        ));
    }
    let parent = dir.parent().unwrap_or(dir);
    let leaf = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = parent.join(format!(".making-{leaf}"));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).map_err(|e| io("cannot make", &tmp, &e))?;
    let made = (|| {
        for (src, to) in files {
            // std's copy is fclonefileat on APFS: instant, and the blocks stay shared.
            fs::copy(src, tmp.join(to)).map_err(|e| io("cannot clone", src, &e))?;
        }
        write_atomic(&tmp.join(VM_JSON), bundle.to_json().as_bytes())?;
        fs::rename(&tmp, dir).map_err(|e| io("cannot put in place", dir, &e))
    })();
    if made.is_err() {
        let _ = fs::remove_dir_all(&tmp);
    }
    made
}

/// Clones the bundle at `from` to `to` with a new identity, at `size` where it names one.
///
/// # Errors
/// `not_found`, `engine` while `from` runs or is suspended or when cloning fails, `exists`, `usage`
/// for a size below the least.
pub fn clone(from: &Path, to: &Path, size: Size) -> Result<Bundle, Failure> {
    let b = read(from)?;
    if held(from) {
        return Err(Failure::new(
            Code::Engine,
            format!("{} is running: stop it to clone it", from.display()),
        ));
    }
    // Its disk is as the save left it: what the guest had not written yet is in the saved memory
    // alone, which a clone does not take.
    if from.join(STATE).exists() {
        return Err(Failure::new(
            Code::Engine,
            format!(
                "{} is suspended: `twin up` it and stop it to clone it",
                from.display()
            ),
        ));
    }
    // The machine identifier stays: the guest's macOS is bound to it. Only the MAC is new.
    let b = b.with_mac(random_mac()?).sized(size)?;
    let mut files = vec![(from.join(DISK), DISK)];
    // A Linux guest's EFI variable store is made on its first boot: a bundle never started has none.
    if from.join(AUX).is_file() || !b.aux_made_at_boot() {
        files.push((from.join(AUX), AUX));
    }
    if from.join(SEED).is_file() {
        files.push((from.join(SEED), SEED));
    }
    make(to, &b, &files)?;
    Ok(b)
}

/// Makes a bundle at `to` from a Tart VM folder.
///
/// # Errors
/// `engine` for a folder that is no Tart VM, `unsupported` for one of another OS, then as `make`.
pub fn import_tart(from: &Path, to: &Path, size: Size) -> Result<Bundle, Failure> {
    let missing: Vec<&str> = ["config.json", "disk.img", "nvram.bin"]
        .into_iter()
        .filter(|f| !from.join(f).is_file())
        .collect();
    if !missing.is_empty() {
        return Err(Failure::new(
            Code::Engine,
            format!(
                "{} is not a VM image: no {}",
                from.display(),
                missing.join(", ")
            ),
        ));
    }
    let config = from.join("config.json");
    let text = fs::read_to_string(&config).map_err(|e| io("cannot read", &config, &e))?;
    let b = Bundle::from_tart(&text, random_mac()?)?.sized(size)?;
    make(
        to,
        &b,
        &[(from.join("disk.img"), DISK), (from.join("nvram.bin"), AUX)],
    )?;
    Ok(b)
}

/// The live runner's record, if a runner holds the bundle and its machine runs.
#[must_use]
pub fn running(dir: &Path) -> Option<RunRecord> {
    // Before the record is read: what the holder of the lock wrote, never what one before it left.
    let held = run_lock::is_held(dir);
    let text = read_private(&dir.join(RUN_JSON)).ok()?;
    let rec = RunRecord::from_json(&text).ok()?;
    (held || run_lock::is_older_runner(dir, rec.pid)).then_some(rec)
}

/// Whether a runner holds the bundle in `dir`: one that still starts its machine included, and one
/// of an older `twin` whose record this version cannot read, as its control socket answers then.
#[must_use]
pub fn held(dir: &Path) -> bool {
    run_lock::is_held(dir)
        || running(dir).is_some()
        || UnixStream::connect(dir.join(CONTROL)).is_ok()
}

/// Writes the runner's record, and which `twin` it is.
///
/// # Errors
/// `engine` when it cannot be written.
pub fn write_run(dir: &Path, rec: &RunRecord) -> Result<(), Failure> {
    run_version::note(dir, rec.pid);
    write_private(&dir.join(RUN_JSON), rec.to_json().as_bytes())
}

/// Forgets the runner's record and its sockets.
pub fn clear_run(dir: &Path) {
    for f in [RUN_JSON, CONTROL, AGENT] {
        let _ = fs::remove_file(dir.join(f));
    }
    run_version::forget(dir);
}

/// The framework's description of the bundle's machine.
///
/// # Errors
/// `engine` for an identity that is not base64.
pub fn machine_spec(
    dir: &Path,
    b: &Bundle,
    suspendable: bool,
    shares: Vec<twin_vz::Share>,
) -> Result<twin_vz::MachineSpec, Failure> {
    let decode = |what: &str, text: &str| {
        STANDARD
            .decode(text)
            .map_err(|e| Failure::new(Code::Engine, format!("vm.json {what}: {e}")))
    };
    Ok(twin_vz::MachineSpec {
        cpus: b.cpus,
        memory: b.memory_mib.saturating_mul(1024 * 1024),
        display: twin_vz::Display {
            width: b.display.width,
            height: b.display.height,
            ppi: b.display.ppi,
        },
        disk: dir.join(DISK),
        extra_disks: [dir.join(SEED)]
            .into_iter()
            .filter(|p| p.is_file())
            .collect(),
        platform: match &b.platform {
            Platform::Mac {
                hardware_model,
                machine_id,
            } => twin_vz::Platform::Mac {
                aux: dir.join(AUX),
                hardware_model: decode("hardwareModel", hardware_model)?,
                machine_id: decode("machineId", machine_id)?,
            },
            Platform::Linux => twin_vz::Platform::Linux { efi: dir.join(AUX) },
        },
        mac: b.mac.clone(),
        shares,
        suspendable,
    })
}

#[cfg(test)]
#[path = "vm_store_tests.rs"]
mod tests;
