//! `twin image install <name> --os windows` (docs/CONTRACT.md T58): every flag read and checked
//! before anything is asked of the network, and the environment the `qemu` engine reads (`PATH`,
//! `$TWIN_WINDOWS_CATALOG`, `$TWIN_VIRTIO_WIN`, `$TWIN_GUEST_WINDOWS`), read here, the app being
//! where the environment is read (LS-CORE-3).

use crate::cli::Args;
use crate::commands::{Done, num, out};
use serde_json::json;
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;
use twin_adapters::twins::Twins;
use twin_adapters::twins_windows::{WindowsEnv, WindowsInstall};
use twin_core::bundle::{DisplaySize, Size};
use twin_core::code::Failure;
use twin_core::record::Os;
use twin_core::win_request::{DEFAULT_DISK_GIB, Edition, Lang, ProductKey};

/// The flags only a Windows install takes.
const WINDOWS_ONLY: &[&str] = &["--lang", "--edition", "--key", "--iso"];
/// How long Setup may take before it is `timeout` (T60).
const TIMEOUT_MS: u64 = 3_600_000;

fn var(name: &str) -> Option<String> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the app is where the environment is read (LS-CORE-3)"
    )]
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

/// `PATH`, where the `qemu` engine finds its programs.
pub(crate) fn path() -> String {
    var("PATH").unwrap_or_default()
}

/// `usage` for a Windows flag given for another OS (T58).
pub(crate) fn refuse_windows_flags(a: &Args, os: Option<Os>) -> Result<(), Failure> {
    if os == Some(Os::Windows) {
        return Ok(());
    }
    match WINDOWS_ONLY.iter().find(|f| a.value(f).is_some()) {
        Some(f) => Err(Failure::usage(format!("{f} is for --os windows"))),
        None => Ok(()),
    }
}

/// `--display WxH[@ppi]` for Windows: at Windows' 200 % (192 ppi) unless `@` says otherwise.
fn display(a: &Args) -> Result<Option<DisplaySize>, Failure> {
    a.value("--display")
        .map(|t| {
            DisplaySize::parse(t).map(|d| DisplaySize {
                ppi: if t.contains('@') { d.ppi } else { 192 },
                ..d
            })
        })
        .transpose()
}

/// Reads the request; nothing is asked of anyone before it holds.
fn request(a: &Args) -> Result<WindowsInstall, Failure> {
    let n = |flag: &str| a.value(flag).map(|t| num::<u64>(flag, t)).transpose();
    let cpus = n("--cpus")?
        .map(|c| u32::try_from(c).map_err(|e| Failure::usage(format!("--cpus: {e}"))))
        .transpose()?;
    Ok(WindowsInstall {
        lang: a.value("--lang").map(Lang::parse).transpose()?,
        edition: a
            .value("--edition")
            .map_or(Ok(Edition::Pro), Edition::parse)?,
        key: a.value("--key").map(ProductKey::parse).transpose()?,
        iso: a.value("--iso").map(PathBuf::from),
        disk_gib: n("--disk")?.unwrap_or(DEFAULT_DISK_GIB),
        size: Size {
            cpus,
            memory_mib: n("--memory")?,
            display: display(a)?,
        },
        bare: a.has("--bare"),
        timeout: Duration::from_millis(n("--timeout")?.unwrap_or(TIMEOUT_MS)),
        env: WindowsEnv {
            path: path(),
            catalog: var("TWIN_WINDOWS_CATALOG"),
            virtio: var("TWIN_VIRTIO_WIN"),
            agent: var("TWIN_GUEST_WINDOWS"),
        },
    })
}

/// `twin image install <name> --os windows`; progress on stderr, a line a step.
pub(crate) fn install(home: PathBuf, a: &Args, name: &str) -> Result<Done, Failure> {
    let how = request(a)?;
    let start = twin_adapters::clock::now();
    Twins::new(home).image_install_windows(name, &how, &|line| {
        let _ = writeln!(std::io::stderr(), "{line}");
    })?;
    let ms = start.elapsed().as_millis();
    out(
        json!({ "image": name, "os": "windows", "bare": how.bare, "ms": ms }),
        format!("image {name} (windows) installed in {} s", ms / 1000),
    )
}
