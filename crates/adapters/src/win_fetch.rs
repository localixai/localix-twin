//! Where a Windows install's files come from, fetched (docs/CONTRACT.md T58): the media catalog
//! (a cabinet macOS's own `/usr/bin/tar` unpacks, or `products.xml` itself), and large files
//! downloaded in several ranges at once through the system's curl, each range resumed where a cut
//! left it, joined, and checked against the digest the catalog or `twin` gives. A file whose digest
//! is not that one is removed with every part of it; one already in the cache is not fetched again.

use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use twin_core::code::{Code, Failure};
use twin_core::win_catalog::{CatalogForm, CatalogUrl, Digest};

/// A file this large or larger is fetched in [`RANGES`] ranges at once.
const SPLIT_FROM: u64 = 64 * 1024 * 1024;
const RANGES: u64 = 8;

fn engine(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {e}"))
}

/// `products.xml` of the catalog at `url`, its download kept in `work` and removed.
///
/// # Errors
/// `unreachable` when the catalog does not answer, `engine` for a cabinet without the file.
pub fn catalog(url: &CatalogUrl, work: &Path) -> Result<String, Failure> {
    fs::create_dir_all(work).map_err(|e| engine("cannot make the work folder", e))?;
    let file = work.join("catalog");
    let out = Command::new("/usr/bin/curl")
        .args([
            "--fail",
            "--location",
            "--silent",
            "--show-error",
            "--max-time",
            "120",
        ])
        .arg("--output")
        .arg(&file)
        .arg(url.as_str())
        .output()
        .map_err(|e| engine("cannot run curl", e))?;
    if !out.status.success() {
        let _ = fs::remove_file(&file);
        return Err(Failure::new(
            Code::Unreachable,
            format!(
                "the catalog {} does not answer: {}",
                url.as_str(),
                String::from_utf8_lossy(&out.stderr).trim()
            ),
        ));
    }
    let bytes = fs::read(&file).map_err(|e| engine("cannot read the catalog", e));
    let text = bytes.and_then(|b| match CatalogForm::sniff(&b) {
        CatalogForm::Xml => Ok(String::from_utf8_lossy(&b).into_owned()),
        CatalogForm::Cab => unpack(&file),
    });
    let _ = fs::remove_file(&file);
    text
}

/// `products.xml` out of the cabinet at `cab`: macOS's bsdtar reads cabinets.
fn unpack(cab: &Path) -> Result<String, Failure> {
    let out = Command::new("/usr/bin/tar")
        .arg("-xOf")
        .arg(cab)
        .arg("products.xml")
        .output()
        .map_err(|e| engine("cannot run tar", e))?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err(Failure::new(
            Code::Engine,
            format!(
                "the catalog's cabinet holds no products.xml: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ),
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn part(to: &Path, i: u64) -> PathBuf {
    PathBuf::from(format!("{}.part{i}", to.display()))
}

/// Fetches `url`, `size` bytes, to `to` unless it is there, and checks it against `digest`.
///
/// # Errors
/// `engine` when the download is cut (run again to resume) or its digest is not `digest`; then
/// the file and its parts are gone.
pub fn fetch(
    url: &str,
    size: u64,
    digest: &Digest,
    to: &Path,
    say: &dyn Fn(&str),
) -> Result<(), Failure> {
    if to.is_file() {
        say(&format!("{} is in the cache", to.display()));
        return Ok(());
    }
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir).map_err(|e| engine("cannot make the cache", e))?;
    }
    let n = if size >= SPLIT_FROM { RANGES } else { 1 };
    let each = size.div_ceil(n);
    say(&format!(
        "downloading {url} ({} MB, {n} ranges at once)",
        size / 1_000_000
    ));
    let ranges: Vec<(u64, u64, u64)> = (0..n)
        .map(|i| (i, i * each, ((i + 1) * each).min(size).saturating_sub(1)))
        .collect();
    let results: Vec<Result<(), Failure>> = std::thread::scope(|s| {
        let mut running = Vec::new();
        for &(i, from, last) in &ranges {
            running.push(s.spawn(move || range(url, &part(to, i), from, last)));
        }
        running
            .into_iter()
            .map(|h| {
                h.join()
                    .unwrap_or_else(|_| Err(engine("a range", "its thread panicked")))
            })
            .collect()
    });
    results.into_iter().collect::<Result<Vec<()>, Failure>>()?;
    join(to, n)?;
    let ok = matches_digest(to, digest);
    if !matches!(ok, Ok(true)) {
        let _ = fs::remove_file(to);
    }
    match ok? {
        true => Ok(()),
        false => Err(Failure::new(
            Code::Engine,
            format!(
                "the download of {url} is not the file the catalog names: its {} differs; it was removed",
                name_of(digest)
            ),
        )),
    }
}

/// Bytes `from` to `last` of `url` into `file`, from where an earlier, cut download left it.
fn range(url: &str, file: &Path, from: u64, last: u64) -> Result<(), Failure> {
    let want = last + 1 - from;
    let have = fs::metadata(file).map(|m| m.len()).unwrap_or(0);
    if have >= want {
        return Ok(());
    }
    let out = OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .map_err(|e| engine("cannot write the download", e))?;
    let status = Command::new("/usr/bin/curl")
        .args([
            "--fail",
            "--location",
            "--silent",
            "--show-error",
            "--retry",
            "3",
        ])
        .arg("--range")
        .arg(format!("{}-{last}", from + have))
        .arg(url)
        .stdout(out)
        .stderr(Stdio::inherit())
        .status()
        .map_err(|e| engine("cannot run curl", e))?;
    let got = fs::metadata(file).map(|m| m.len()).unwrap_or(0);
    if status.success() && got == want {
        Ok(())
    } else {
        Err(Failure::new(
            Code::Engine,
            format!("downloading {url} was cut ({status}); run again to resume"),
        ))
    }
}

/// The parts joined into `to`, then removed.
fn join(to: &Path, n: u64) -> Result<(), Failure> {
    let tmp = PathBuf::from(format!("{}.joining", to.display()));
    let mut out = fs::File::create(&tmp).map_err(|e| engine("cannot join the download", e))?;
    for i in 0..n {
        let mut p = fs::File::open(part(to, i)).map_err(|e| engine("cannot read a range", e))?;
        std::io::copy(&mut p, &mut out).map_err(|e| engine("cannot join the download", e))?;
    }
    fs::rename(&tmp, to).map_err(|e| engine("cannot keep the download", e))?;
    for i in 0..n {
        let _ = fs::remove_file(part(to, i));
    }
    Ok(())
}

fn name_of(d: &Digest) -> &'static str {
    match d {
        Digest::Sha1(_) => "SHA-1",
        Digest::Sha256(_) => "SHA-256",
    }
}

/// Whether the file at `p` has `digest`.
///
/// # Errors
/// `engine` when `shasum` cannot run.
pub fn matches_digest(p: &Path, digest: &Digest) -> Result<bool, Failure> {
    let (bits, want) = match digest {
        Digest::Sha1(d) => ("1", d),
        Digest::Sha256(d) => ("256", d),
    };
    let out = Command::new("/usr/bin/shasum")
        .args(["-a", bits])
        .arg(p)
        .output()
        .map_err(|e| engine("cannot run shasum", e))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let got = text.split_whitespace().next().unwrap_or_default();
    Ok(out.status.success() && got.eq_ignore_ascii_case(want))
}
