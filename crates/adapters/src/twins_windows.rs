//! `twin image install <name> --os windows` (docs/CONTRACT.md T58-T60): the request checked before
//! anything is asked, the programs brought, the media fetched from Microsoft's catalog (or the
//! person's ISO, or the pinned ISO when the catalog does not answer), the install medium written,
//! a new `qemu` machine made and Windows Setup run on it with no one at the screen, until the
//! agent announces itself at the first sign-in. The image exists only once that happened.

use crate::qemu_store::{self, BOOTED, DISK, VARS};
use crate::twins::Twins;
use crate::vz_runner::Options;
use crate::win_fetch;
use crate::win_media_run::{self, Inputs};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::channel;
use std::time::Duration;
use twin_core::bundle::{Bundle, Size};
use twin_core::code::{Code, Failure};
use twin_core::name::TwinName;
use twin_core::qemu_args::Phase;
use twin_core::unattend::Answers;
use twin_core::win_catalog::{self, CatalogUrl};
use twin_core::win_media::Source;
use twin_core::win_request::{Edition, Lang, ProductKey};

/// What the environment named, read by the app.
#[derive(Clone, Debug, Default)]
pub struct WindowsEnv {
    /// `PATH`, where QEMU and wimlib are found.
    pub path: String,
    /// `$TWIN_WINDOWS_CATALOG`.
    pub catalog: Option<String>,
    /// `$TWIN_VIRTIO_WIN`: a virtio-win disc the person has.
    pub virtio: Option<String>,
    /// `$TWIN_GUEST_WINDOWS`: the agent for Windows.
    pub agent: Option<String>,
}

/// A Windows image asked for (T58), every value already parsed.
#[derive(Clone, Debug)]
pub struct WindowsInstall {
    /// `--lang`; the Mac's language, else `en-us`, when none.
    pub lang: Option<Lang>,
    /// `--edition`.
    pub edition: Edition,
    /// `--key`.
    pub key: Option<ProductKey>,
    /// `--iso`.
    pub iso: Option<PathBuf>,
    /// `--disk` in GiB.
    pub disk_gib: u64,
    /// `--cpus`, `--memory`, `--display`.
    pub size: Size,
    /// `--bare`.
    pub bare: bool,
    /// `--timeout`.
    pub timeout: Duration,
    /// The environment.
    pub env: WindowsEnv,
}

fn engine(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {e}"))
}

/// Why a bare Windows image cannot be prepared by this `twin` yet (T61 runs through the agent).
#[must_use]
pub fn prepare_needs_agent(from: &str) -> Failure {
    Failure::new(
        Code::Unsupported,
        format!(
            "image prepare on Windows runs through the Windows agent, which this twin does not \
             carry yet; the install stays as {from}"
        ),
    )
}

/// The Mac's language as a tag, when it reads as one.
fn host_lang() -> Option<Lang> {
    let out = Command::new("/usr/bin/defaults")
        .args(["read", "-g", "AppleLocale"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let tag = text.trim().split('@').next()?.replace('_', "-");
    Lang::parse(&tag).ok()
}

impl Twins {
    /// Makes Windows image `name` as `how` says; `say` hears each step.
    ///
    /// # Errors
    /// `invalid_name`, `exists`, `usage` for a language or edition the source lacks, `engine` for
    /// a catalog refused, a missing program or agent, a digest that differs, `timeout` past
    /// `how.timeout`, `unsupported` for the prepare without `--bare`.
    pub fn image_install_windows(
        &self,
        name: &str,
        how: &WindowsInstall,
        say: &dyn Fn(&str),
    ) -> Result<(), Failure> {
        let name = TwinName::parse(name)?.as_str().to_owned();
        let images = self.store.images();
        if images.join(&name).exists() {
            return Err(Failure::new(Code::Exists, format!("image {name} exists")));
        }
        let catalog = match (&how.iso, &how.env.catalog) {
            (Some(_), _) => None,
            (None, Some(url)) => Some(CatalogUrl::parse(url)?),
            (None, None) => Some(CatalogUrl::microsoft()),
        };
        let tools = crate::qemu_tools::ensure(&how.env.path, say)?;
        let agent = crate::guest_bin::windows_agent(how.env.agent.as_deref())?;
        let virtio = how.env.virtio.as_deref().map(PathBuf::from).ok_or_else(|| {
            Failure::new(
                Code::Engine,
                "no virtio-win disc: name one with TWIN_VIRTIO_WIN (its pinned download is not in this twin yet)",
            )
        })?;
        let cache = self.store.cache().join("windows");
        let (source, lang) = self.windows_source(how, catalog.as_ref(), &cache, say)?;
        let into = if how.bare {
            name
        } else {
            format!("{name}-bare")
        };
        let dir = images.join(format!(".making-{into}"));
        let made = (|| {
            windows_machine(how, &dir, &tools.img, &tools.qemu.vars)?;
            let medium = dir.join("medium.img");
            let answers = Answers::new(lang, how.edition, how.key.clone());
            let inputs = Inputs {
                wimlib: &tools.wimlib,
                source: (&source.0, source.1),
                edition: how.edition,
                answers: &answers,
                virtio: &virtio,
                agent: &agent,
            };
            win_media_run::make(&inputs, &cache.join(format!("work-{into}")), &medium, say)?;
            setup(&dir, &medium, how, say)?;
            let _ = fs::remove_file(&medium);
            fs::rename(&dir, images.join(&into))
                .map_err(|e| engine("cannot put the image in place", e))
        })();
        if made.is_err() {
            let _ = fs::remove_dir_all(&dir);
        }
        made?;
        if how.bare {
            return Ok(());
        }
        Err(prepare_needs_agent(&into))
    }

    /// The source file and its kind, and the language installed.
    fn windows_source(
        &self,
        how: &WindowsInstall,
        catalog: Option<&CatalogUrl>,
        cache: &Path,
        say: &dyn Fn(&str),
    ) -> Result<((PathBuf, Source), Lang), Failure> {
        let asked = how.lang.clone();
        let Some(url) = catalog else {
            let lang = asked.or_else(host_lang).unwrap_or_else(Lang::en_us);
            let iso = how.iso.clone().unwrap_or_default();
            return Ok(((iso, Source::Iso), lang));
        };
        say(&format!("reading the catalog {}", url.as_str()));
        let xml = match win_fetch::catalog(url, &self.store.cache().join("catalog")) {
            Ok(xml) => xml,
            Err(e) if e.code == Code::Unreachable && url.is_microsoft() => {
                let lang = asked.unwrap_or_else(Lang::en_us);
                let pinned = win_catalog::fallback(&lang).ok_or(e)?;
                let to = cache.join(format!("{}.iso", pinned.sha256));
                say("the catalog does not answer: Microsoft's pinned ISO instead");
                win_fetch::fetch(pinned.url, pinned.size, &pinned.digest(), &to, say)?;
                return Ok(((to, Source::Iso), lang));
            }
            Err(e) => return Err(e),
        };
        let lang = match asked {
            Some(l) => l,
            None => host_lang()
                .filter(|l| win_catalog::pick(&xml, l).is_ok())
                .unwrap_or_else(Lang::en_us),
        };
        let esd = win_catalog::pick(&xml, &lang)?;
        let to = cache.join(esd.cache_name());
        win_fetch::fetch(&esd.url, esd.size, &esd.digest, &to, say)?;
        Ok(((to, Source::Esd), lang))
    }
}

/// A new machine in `dir`: its description, its sparse disk, the firmware's empty variables
/// and the agent's token; it boots cold until its image is prepared.
fn windows_machine(
    how: &WindowsInstall,
    dir: &Path,
    img: &Path,
    vars: &Path,
) -> Result<(), Failure> {
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir).map_err(|e| engine("cannot make the image", e))?;
    let b = Bundle::for_windows(crate::vm_store::random_mac()?, how.size)?;
    crate::store::write_atomic(&dir.join(crate::vm_store::VM_JSON), b.to_json().as_bytes())?;
    let status = Command::new(img)
        .args(["create", "-q", "-f", "qcow2"])
        .arg(dir.join(DISK))
        .arg(format!("{}G", how.disk_gib))
        .status()
        .map_err(|e| engine("cannot run qemu-img", e))?;
    if !status.success() {
        return Err(engine("qemu-img create failed", status));
    }
    fs::copy(vars, dir.join(VARS))
        .map_err(|e| engine("cannot copy the firmware's variables", e))?;
    fs::write(dir.join(BOOTED), b"").map_err(|e| engine("cannot mark the image", e))?;
    qemu_store::new_token(dir)
}

/// Runs Windows Setup on the machine in `dir` until its agent announces itself, then shuts it
/// down (T59, T60).
fn setup(
    dir: &Path,
    medium: &Path,
    how: &WindowsInstall,
    say: &dyn Fn(&str),
) -> Result<(), Failure> {
    let opts = Options {
        path: how.env.path.clone(),
        ..Options::default()
    };
    let phase = Phase::Setup {
        medium: medium.display().to_string(),
    };
    let (tx, rx) = channel();
    std::thread::scope(|s| {
        let runner = s.spawn(|| {
            crate::qemu_runner::run_phase(dir, &opts, phase, |_| {
                let _ = tx.send(());
                Ok(())
            })
        });
        if rx.recv().is_err() {
            return runner
                .join()
                .unwrap_or_else(|_| Err(engine("Setup", "the runner panicked")));
        }
        say("Windows Setup runs; waiting for the agent at the first sign-in");
        let announced = crate::vz_ready::announced(dir, how.timeout);
        let stop = match &announced {
            Ok(true) => crate::vz_runner::Command::Stop,
            Ok(false) | Err(_) => crate::vz_runner::Command::Kill,
        };
        let _ = crate::vz_runner::control(dir, stop);
        let ran = runner
            .join()
            .unwrap_or_else(|_| Err(engine("Setup", "the runner panicked")));
        match announced? {
            true => ran,
            false => Err(Failure::new(
                Code::Timeout,
                format!(
                    "Windows Setup did not end with the agent announced within {} s",
                    how.timeout.as_secs()
                ),
            )),
        }
    })
}
