//! Downloads into the cache (docs/CONTRACT.md T12, T54, T69), through the system's curl, which
//! knows this Mac's proxies and certificates. The bytes come through this process into
//! `<file>.part`, so whoever asked hears each of them as it comes. A download that was cut goes on
//! from the byte it had: by itself a few times, and at the next run after that. One that never
//! began fails at once, as nothing says that waiting would help.

use crate::clock::{now, sleep_until};
use crate::image_making::Hold;
use crate::restore_cache::{PART, beside, sized};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_core::linux_image::digest_matches;
use twin_core::units::size as amount;

const CURL: &str = "/usr/bin/curl";
/// The waits before a download that was cut is tried again, from the first after every byte.
const AGAIN: [Duration; 4] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
];

/// Hears the bytes that are here and, where it is known, how many there are in all.
pub(crate) type Heard<'a> = &'a mut dyn FnMut(u64, Option<u64>);

fn engine(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {e}"))
}

/// How one call ended.
enum Ended {
    /// The server sent all it has.
    Whole,
    /// The server has no part of a file to give: from the start again.
    NoParts,
    /// The connection did not come or did not last.
    Cut(String),
    /// The server says no.
    Refused(String),
}

fn len(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |at| at.len())
}

/// Gets `url` from byte `from` on, onto the end of `part`; `heard` hears the bytes in the file. curl
/// has `hold` too, so one that outlives this process keeps a second download waiting for its end.
fn once(
    url: &str,
    (part, from): (&Path, u64),
    hold: &Hold,
    heard: &mut dyn FnMut(u64),
) -> Result<Ended, Failure> {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(part)
        .map_err(|e| engine("cannot write the download", e))?;
    let mut curl = Command::new(CURL);
    curl.args(["--fail", "--location", "--silent", "--show-error"])
        // A connection that stands still for a minute is a cut one.
        .args(["--connect-timeout", "30", "--speed-limit", "1"])
        .args(["--speed-time", "60", "--write-out", "%{stderr}%{http_code}"]);
    if from > 0 {
        curl.args(["--continue-at", &from.to_string()]);
    }
    let mut child = curl
        .arg(url)
        .stdin(hold.share()?)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| engine("cannot run curl", e))?;
    let written = child
        .stdout
        .take()
        .map_or(Ok(()), |body| keep(body, &mut file, from, heard));
    if written.is_err() {
        let _ = child.kill();
    }
    let out = child
        .wait_with_output()
        .map_err(|e| engine("cannot run curl", e))?;
    written.map_err(|e| engine("cannot write the download", e))?;
    let said = String::from_utf8_lossy(&out.stderr);
    let (why, http) = said.rsplit_once('\n').unwrap_or(("", &said));
    let why = why.trim().trim_start_matches("curl: ").to_owned();
    Ok(match (out.status.code(), http.trim()) {
        (Some(0), _) => Ended::Whole,
        // Asked for what follows the last byte: there was nothing more to get.
        (_, "416") => Ended::Whole,
        (Some(33), _) => Ended::NoParts,
        (_, http) if http.starts_with('4') => Ended::Refused(why),
        (Some(_) | None, _) => Ended::Cut(why),
    })
}

fn keep(
    mut body: impl Read,
    file: &mut File,
    from: u64,
    heard: &mut dyn FnMut(u64),
) -> std::io::Result<()> {
    let (mut buf, mut have) = (vec![0u8; 256 << 10], from);
    loop {
        let n = match body.read(&mut buf) {
            Ok(0) => return Ok(()),
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        file.write_all(buf.get(..n).unwrap_or_default())?;
        have = have.saturating_add(u64::try_from(n).unwrap_or(u64::MAX));
        heard(have);
    }
}

/// How large the file at `url` is, where its server says so.
fn size_of(url: &str) -> Option<u64> {
    let out = Command::new(CURL)
        .args(["--fail", "--location", "--silent", "--head"])
        .args(["--max-time", "30", "--output", "/dev/null"])
        .args(["--write-out", "%header{content-length}"])
        .arg(url)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

/// Downloads `url` to `to`, going on from what an earlier try left; `size` is its bytes, asked of
/// the server when none. `hold` is the lock of `to`'s folder.
///
/// # Errors
/// `engine` when the server refuses it, the connection is cut again and again, or the disk is full;
/// what came so far stays for the next try.
pub(crate) fn download(
    url: &str,
    (to, size): (&Path, Option<u64>),
    hold: &Hold,
    heard: Heard<'_>,
) -> Result<(), Failure> {
    let part = beside(to, PART);
    let size = size.or_else(|| size_of(url));
    let failed = |why: &str| {
        let stays = sized(&part).map_or_else(String::new, |what| format!(" {what}"));
        let why = format!("downloading {url} failed ({why}); run again to resume{stays}");
        Failure::new(Code::Engine, why)
    };
    let mut waits = [].iter();
    loop {
        let from = len(&part);
        if size.is_some_and(|size| from > size) {
            // Not what this server has: from the start.
            fs::remove_file(&part).map_err(|e| engine("cannot remove a spoiled download", e))?;
            continue;
        }
        heard(from, size);
        if from > 0 && size == Some(from) {
            break;
        }
        let ended = once(url, (&part, from), hold, &mut |have| heard(have, size))?;
        let cut = match ended {
            Ended::Whole if size.is_none_or(|size| len(&part) == size) => break,
            Ended::Whole => "the connection ended before the file did".to_owned(),
            Ended::NoParts => {
                fs::remove_file(&part).map_err(|e| engine("cannot start again", e))?;
                continue;
            }
            Ended::Refused(why) => return Err(failed(&why)),
            Ended::Cut(why) => why,
        };
        if len(&part) > from {
            waits = AGAIN.iter();
        }
        match waits.next() {
            Some(wait) => sleep_until(now() + *wait),
            None => return Err(failed(&cut)),
        }
    }
    fs::rename(&part, to).map_err(|e| engine("cannot keep the download", e))
}

/// A file whose bytes are known before it is downloaded.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pinned<'a> {
    /// Where it is.
    pub(crate) url: &'a str,
    /// Its SHA-256.
    pub(crate) sha256: &'a str,
    /// How many bytes it has.
    pub(crate) size: u64,
}

impl Pinned<'_> {
    /// Its bytes that are at `to`, whole or in part.
    pub(crate) fn here(&self, to: &Path) -> u64 {
        let whole = len(to);
        let have = if whole > 0 {
            whole
        } else {
            len(&beside(to, PART))
        };
        have.min(self.size)
    }

    /// Gets it to `to` unless it is there, and checks it against its SHA-256 either way; one that is
    /// something else is removed, so the next run downloads it again.
    ///
    /// # Errors
    /// As [`download`], or `engine` for a file that is not the pinned one.
    pub(crate) fn get(&self, to: &Path, hold: &Hold, heard: Heard<'_>) -> Result<(), Failure> {
        if !to.is_file() {
            download(self.url, (to, Some(self.size)), hold, heard)?;
        }
        let out = Command::new("/usr/bin/shasum")
            .args(["-a", "256"])
            .arg(to)
            .output()
            .map_err(|e| engine("cannot run shasum", e))?;
        if !out.status.success() {
            let why = String::from_utf8_lossy(&out.stderr);
            return Err(engine("shasum failed", why.trim()));
        }
        if digest_matches(&String::from_utf8_lossy(&out.stdout), self.sha256) {
            return Ok(());
        }
        let _ = fs::remove_file(to);
        Err(engine(
            "the download is not the published file",
            format!(
                "its SHA-256 is not {}; run again to download it again",
                self.sha256
            ),
        ))
    }
}

/// Says a download's bytes in words, a line each tenth of it, for a command whose progress is lines.
pub(crate) fn in_lines(say: &dyn Fn(&str)) -> impl FnMut(u64, Option<u64>) + '_ {
    let mut said = None;
    move |have, size| {
        let step = size.map_or(1_000_000_000, |all| all / 10).max(1);
        let at = have / step;
        if said.replace(at) == Some(at) {
            return;
        }
        match size {
            Some(all) => say(&format!("downloaded {} of {}", amount(have), amount(all))),
            None => say(&format!("downloaded {}", amount(have))),
        }
    }
}

// What they run is the Mac's own.
#[cfg(test)]
#[cfg(target_os = "macos")]
#[path = "download_tests.rs"]
mod tests;
