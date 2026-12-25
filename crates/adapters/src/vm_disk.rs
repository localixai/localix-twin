//! A stopped macOS twin's Data volume, opened on the host (docs/CONTRACT.md T43): the disk image
//! attached without mounting, its APFS container found, the volume with the Data role mounted at a
//! folder of ours, then unmounted and detached. Nothing here needs root: the volume mounts with
//! owners ignored, so a file made here belongs to uid 501 in the guest, and a file rewritten in
//! place keeps the owner it had.

use nix::errno::Errno;
use nix::fcntl::{OFlag, openat};
use nix::sys::stat::{Mode, mkdirat};
use serde_json::Value;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::process::Command;
use twin_core::code::{Code, Failure};

fn engine(what: &str, why: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {why}"))
}

/// Runs a host tool and returns its standard output.
pub(crate) fn run(tool: &str, args: &[&std::ffi::OsStr]) -> Result<String, Failure> {
    let out = Command::new(tool)
        .args(args)
        .output()
        .map_err(|e| engine(&format!("cannot run {tool}"), e))?;
    if !out.status.success() {
        return Err(engine(
            &format!("{tool} failed ({})", out.status),
            String::from_utf8_lossy(&out.stderr).trim(),
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn os(s: &str) -> &std::ffi::OsStr {
    std::ffi::OsStr::new(s)
}

/// The Data volume of the APFS container whose store is on `disk` (`diskN`).
fn data_volume(disk: &str) -> Result<String, Failure> {
    let plist = run("diskutil", &[os("apfs"), os("list"), os("-plist")])?;
    let json = Command::new("plutil")
        .args(["-convert", "json", "-o", "-", "-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut c| {
            use std::io::Write as _;
            if let Some(mut i) = c.stdin.take() {
                i.write_all(plist.as_bytes())?;
            }
            c.wait_with_output()
        })
        .map_err(|e| engine("cannot read diskutil's answer", e))?;
    let v: Value = serde_json::from_slice(&json.stdout)
        .map_err(|e| engine("diskutil's answer is not a plist", e))?;
    let prefix = format!("{disk}s");
    let on_disk = |c: &&Value| {
        c.get("PhysicalStores")
            .unwrap_or(&Value::Null)
            .as_array()
            .is_some_and(|s| {
                s.iter().any(|p| {
                    p.get("DeviceIdentifier")
                        .unwrap_or(&Value::Null)
                        .as_str()
                        .is_some_and(|d| d.starts_with(&prefix))
                })
            })
    };
    v.get("Containers")
        .unwrap_or(&Value::Null)
        .as_array()
        .into_iter()
        .flatten()
        .filter(on_disk)
        .flat_map(|c| {
            c.get("Volumes")
                .unwrap_or(&Value::Null)
                .as_array()
                .into_iter()
                .flatten()
        })
        .find(|v| {
            v.get("Roles")
                .unwrap_or(&Value::Null)
                .as_array()
                .is_some_and(|r| r.iter().any(|x| x == "Data"))
        })
        .and_then(|v| {
            v.get("DeviceIdentifier")
                .unwrap_or(&Value::Null)
                .as_str()
                .map(str::to_owned)
        })
        .ok_or_else(|| engine("no Data volume on the disk", "is it a macOS install?"))
}

/// A Data volume mounted at a folder; unmounted and detached by `close`, or when dropped.
pub struct Mounted {
    disk: String,
    at: PathBuf,
    open: bool,
}

/// The attached image's own disk (`diskN`) in `hdiutil attach`'s answer. Its lines are in no set
/// order: the APFS containers synthesized from the image can come first, so the disk is the one
/// with the partition scheme, else the first whole disk named.
pub(crate) fn whole_disk(out: &str) -> Option<&str> {
    let disks = || {
        out.lines().filter_map(|l| {
            let mut w = l.split_whitespace();
            let d = w.next()?.strip_prefix("/dev/")?;
            let whole = d.strip_prefix("disk")?.bytes().all(|b| b.is_ascii_digit());
            whole.then_some((d, w.next().unwrap_or_default()))
        })
    };
    disks()
        .find(|(_, kind)| *kind == "GUID_partition_scheme")
        .or_else(|| disks().next())
        .map(|(d, _)| d)
}

impl Mounted {
    /// Attaches `image` and mounts its Data volume at `at`, made when missing.
    ///
    /// # Errors
    /// `engine` when the image cannot be attached (a running twin holds it) or has no Data volume.
    pub fn open(image: &Path, at: &Path) -> Result<Self, Failure> {
        std::fs::create_dir_all(at).map_err(|e| engine("cannot make the mount point", e))?;
        let attach = [
            os("attach"),
            os("-nomount"),
            os("-imagekey"),
            os("diskimage-class=CRawDiskImage"),
            image.as_os_str(),
        ];
        let out = run("hdiutil", &attach)?;
        let disk = whole_disk(&out)
            .ok_or_else(|| engine("hdiutil named no disk", out.trim()))?
            .to_owned();
        let mut m = Self {
            disk,
            at: at.to_owned(),
            open: true,
        };
        let vol = data_volume(&m.disk)?;
        run(
            "diskutil",
            &[os("mount"), os("-mountPoint"), at.as_os_str(), os(&vol)],
        )
        .inspect_err(|_| m.detach())?;
        Ok(m)
    }

    /// The volume's root.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.at
    }

    fn detach(&mut self) {
        let _ = run("diskutil", &[os("unmount"), self.at.as_os_str()]);
        let _ = run("hdiutil", &[os("detach"), os(&self.disk)]);
        self.open = false;
    }

    /// Unmounts and detaches, saying when it could not.
    ///
    /// # Errors
    /// `engine` when the disk stays attached.
    pub fn close(mut self) -> Result<(), Failure> {
        let _ = run("diskutil", &[os("unmount"), self.at.as_os_str()]);
        let done = run("hdiutil", &[os("detach"), os(&self.disk)]).map(|_| ());
        self.open = false;
        done
    }
}

impl Drop for Mounted {
    fn drop(&mut self) {
        if self.open {
            self.detach();
        }
    }
}

/// Runs SQL on a database file in place, so the file keeps its owner.
///
/// # Errors
/// `engine` when `sqlite3` fails.
pub fn sql(db: &Path, statements: &str) -> Result<(), Failure> {
    run("sqlite3", &[db.as_os_str(), os(statements)]).map(|_| ())
}

/// Writes `bytes` into an existing file in place (the same file, so its owner stays).
///
/// # Errors
/// `engine` when it cannot be written.
pub fn rewrite(path: &Path, bytes: &[u8]) -> Result<(), Failure> {
    use std::io::Write as _;
    std::fs::OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(path)
        .and_then(|mut f| f.write_all(bytes))
        .map_err(|e| engine(&format!("cannot rewrite {}", path.display()), e))
}

/// Opens the folder `name` in the open folder `at`, made when missing; a link is not followed.
fn folder_in(at: &OwnedFd, name: &str) -> nix::Result<OwnedFd> {
    let how = OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC;
    match openat(at, name, how, Mode::empty()) {
        Err(Errno::ENOENT) => {
            mkdirat(at, name, Mode::from_bits_truncate(0o777))?;
            openat(at, name, how, Mode::empty())
        }
        opened => opened,
    }
}

/// Writes `bytes` as the file `path` of the volume mounted at `root`: in place when it is there (so
/// it keeps its owner), its folders made when missing. Whoever ran the guest chose what is on the
/// disk, and a link there would lead to a file of this Mac, so below `root` none is followed.
///
/// # Errors
/// `engine` when something on the way is a link, or the file cannot be written.
pub fn write_inside(root: &Path, path: &str, bytes: &[u8]) -> Result<(), Failure> {
    use std::io::Write as _;
    let write = || -> std::io::Result<()> {
        let mut at = OwnedFd::from(std::fs::File::open(root)?);
        let (folders, name) = path.rsplit_once('/').unwrap_or(("", path));
        for folder in folders.split('/').filter(|f| !f.is_empty()) {
            at = folder_in(&at, folder)?;
        }
        // Not blocking, so a pipe in the file's place is refused instead of waited on.
        let how = OFlag::O_WRONLY
            | OFlag::O_CREAT
            | OFlag::O_NOFOLLOW
            | OFlag::O_NONBLOCK
            | OFlag::O_CLOEXEC;
        let mut file =
            std::fs::File::from(openat(&at, name, how, Mode::from_bits_truncate(0o666))?);
        if !file.metadata()?.is_file() {
            return Err(std::io::Error::other("it is not a file"));
        }
        file.set_len(0)?;
        file.write_all(bytes)
    };
    write().map_err(|e| engine(&format!("cannot write {path} on the twin's disk"), e))
}

/// Removes `key` from the property list at `path` in place (so the file keeps its owner); a
/// missing file or key is already done.
///
/// # Errors
/// `engine` when `plutil` cannot read or write it.
pub fn remove_key(path: &Path, key: &str) -> Result<(), Failure> {
    if !path.is_file() {
        return Ok(());
    }
    let out = Command::new("plutil")
        .args(["-remove", key, "-o", "-"])
        .arg(path)
        .output()
        .map_err(|e| engine("cannot run plutil", e))?;
    if out.status.success() {
        return rewrite(path, &out.stdout);
    }
    let why = String::from_utf8_lossy(&out.stderr);
    if why.contains("No value to remove") {
        Ok(())
    } else {
        Err(engine(&format!("plutil cannot remove {key}"), why.trim()))
    }
}

/// Makes the file at `path` immutable (`chflags uchg`), so nothing in the guest writes it.
///
/// # Errors
/// `engine` when `chflags` fails.
pub fn lock(path: &Path) -> Result<(), Failure> {
    run("chflags", &[os("uchg"), path.as_os_str()]).map(|_| ())
}

#[cfg(test)]
#[path = "vm_disk_tests.rs"]
mod tests;
