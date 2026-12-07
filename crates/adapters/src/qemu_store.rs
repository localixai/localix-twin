//! A `qemu` machine's files (docs/CONTRACT.md T62): `vm.json` (its `os` `windows`), `disk.qcow2`,
//! `vars.fd` (the firmware's variables) and `agent.token`, in an image's folder or beside a twin's
//! `twin.json`; the marks of what its next start loads; and the token's 32 random bytes. Every file
//! is an APFS clone of its source, never a qcow2 backing file, so the states saved inside the disk
//! travel with it.

use crate::store::write_atomic;
use std::fs;
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use twin_core::bundle::{Bundle, Size};
use twin_core::code::{Code, Failure};

/// The disk, holding the saved states.
pub const DISK: &str = "disk.qcow2";
/// The firmware's variables.
pub const VARS: &str = "vars.fd";
/// The agent's token, hex, mode 0600 (T64).
pub const TOKEN: &str = "agent.token";
/// QEMU's machine protocol socket.
pub const MONITOR: &str = "monitor.sock";
/// The runner's socket the guest's announcement reaches (T64).
pub const READY: &str = "ready.sock";
/// Marks a machine started at least once: it boots cold, never from `ready`, from then on.
pub const BOOTED: &str = "booted";
/// Marks a machine whose state `suspend` waits in its disk.
pub const SUSPENDED: &str = "suspended";

fn io(what: &str, path: &Path, e: &std::io::Error) -> Failure {
    Failure::new(Code::Engine, format!("{what} {}: {e}", path.display()))
}

/// Clones the machine at `from` into the folder `to` (made when missing) at `size`; the MAC stays,
/// as each twin's user network is its own and a saved state loads only into the machine it was
/// saved from. A clone whose machine differs from its source's, or of a source with no saved
/// `ready` state (a bare image), boots cold (T62).
///
/// # Errors
/// `not_found` without a bundle, `usage` for a size below the least, `engine` when a file cannot
/// be cloned.
pub fn clone(from: &Path, to: &Path, size: Size) -> Result<Bundle, Failure> {
    let source = crate::vm_store::read(from)?;
    let b = source.sized(size)?;
    fs::create_dir_all(to).map_err(|e| io("cannot make", to, &e))?;
    for f in [DISK, VARS, TOKEN] {
        // std's copy is fclonefileat on APFS: instant, and the blocks stay shared.
        fs::copy(from.join(f), to.join(f)).map_err(|e| io("cannot clone", &from.join(f), &e))?;
    }
    if b != source || from.join(BOOTED).exists() {
        fs::write(to.join(BOOTED), b"").map_err(|e| io("cannot write", &to.join(BOOTED), &e))?;
    }
    write_atomic(&to.join(crate::vm_store::VM_JSON), b.to_json().as_bytes())?;
    Ok(b)
}

/// A new token: 32 random bytes as hex, written 0600 into `dir`.
///
/// # Errors
/// `engine` when the system's randomness or the file cannot be had.
pub fn new_token(dir: &Path) -> Result<(), Failure> {
    let mut bytes = [0u8; 32];
    let dev = Path::new("/dev/urandom");
    fs::File::open(dev)
        .and_then(|mut f| f.read_exact(&mut bytes))
        .map_err(|e| io("cannot read", dev, &e))?;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let path = dir.join(TOKEN);
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .and_then(|mut f| std::io::Write::write_all(&mut f, hex.as_bytes()))
        .map_err(|e| io("cannot write", &path, &e))
}

/// The machine's agent token.
///
/// # Errors
/// `engine` when it cannot be read or is not 64 hex digits.
pub fn token(dir: &Path) -> Result<String, Failure> {
    let path = dir.join(TOKEN);
    let t = fs::read_to_string(&path).map_err(|e| io("cannot read", &path, &e))?;
    let t = t.trim().to_owned();
    if t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(t)
    } else {
        Err(Failure::new(
            Code::Engine,
            format!("{} holds no token", path.display()),
        ))
    }
}

/// Forgets a runner's record and its sockets.
pub fn clear_run(dir: &Path) {
    crate::vm_store::clear_run(dir);
    for f in [MONITOR, READY] {
        let _ = fs::remove_file(dir.join(f));
    }
}
