//! Installing macOS into a new image from Apple's restore image (docs/CONTRACT.md T12): the newest
//! one for this Mac is downloaded into the cache once (resumed when cut), read, and installed onto
//! a fresh machine; the image appears only when the install finished.

use crate::twins::Twins;
use crate::vm_store::{self, AUX, DISK, VM_JSON};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::channel;
use twin_core::bundle::{Bundle, DisplaySize};
use twin_core::code::{Code, Failure};
use twin_core::name::TwinName;

/// What to install and on what machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Install {
    /// A restore image on disk; none means the newest Apple offers for this Mac.
    pub ipsw: Option<PathBuf>,
    /// The disk's size in GiB (a sparse file: it takes only what the guest writes).
    pub disk_gib: u64,
    /// Virtual CPUs, raised to what the image needs.
    pub cpus: u32,
    /// Memory in MiB, raised to what the image needs.
    pub memory_mib: u64,
    /// The display; a 14-inch laptop's when none (T12).
    pub display: Option<DisplaySize>,
    /// Keep a restore image this install downloaded (about 18 GB) in the cache for the next one.
    /// One named with `ipsw` is the person's and always stays.
    pub keep_ipsw: bool,
}

fn engine(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {e}"))
}

/// Downloads `url` to `to`, resuming a cut download, through the system's curl.
pub(crate) fn download(url: &str, to: &Path, say: &dyn Fn(&str)) -> Result<(), Failure> {
    let part = PathBuf::from(format!("{}.part", to.display()));
    say(&format!("downloading {url}"));
    let status = Command::new("/usr/bin/curl")
        .args(["--fail", "--location", "--retry", "3", "--continue-at", "-"])
        .arg("--output")
        .arg(&part)
        .arg(url)
        .status()
        .map_err(|e| engine("cannot run curl", e))?;
    if !status.success() {
        return Err(Failure::new(
            Code::Engine,
            format!("downloading {url} failed ({status}); run again to resume"),
        ));
    }
    fs::rename(&part, to).map_err(|e| engine("cannot keep the download", e))
}

impl Twins {
    /// The restore image to install: the one given, or the newest for this Mac, downloaded into
    /// the cache unless it is there.
    fn restore_image(&self, how: &Install, say: &dyn Fn(&str)) -> Result<PathBuf, Failure> {
        if let Some(p) = &how.ipsw {
            return Ok(p.clone());
        }
        let latest = twin_vz::latest().map_err(|e| Failure::new(Code::Engine, e.to_string()))?;
        say(&format!(
            "newest macOS for this Mac: {} ({})",
            latest.version, latest.build
        ));
        let dir = self.store.cache().join("ipsw");
        fs::create_dir_all(&dir).map_err(|e| engine("cannot make the cache", e))?;
        let file = dir.join(format!("{}.ipsw", latest.build));
        if !file.is_file() {
            download(&latest.url, &file, say)?;
        }
        Ok(file)
    }

    /// Installs macOS into new image `name`. The machine lives on the main queue, so this runs
    /// from the process's main thread (see `twin_vz::run_on_main`); `say` hears the progress.
    ///
    /// # Errors
    /// `invalid_name`, `exists`, `engine` for a download, an image for another Mac, or the
    /// installer's own failure.
    pub fn image_install_from_main(
        home: PathBuf,
        name: &str,
        how: Install,
        say: impl Fn(&str) + Send + Sync + 'static,
    ) -> Result<Bundle, Failure> {
        let name = TwinName::parse(name)?.as_str().to_owned();
        twin_vz::run_on_main(move || Self::new(home).image_install(&name, &how, &say))
            .map_err(|e| Failure::new(Code::Engine, e.to_string()))?
    }

    fn image_install(
        &self,
        name: &str,
        how: &Install,
        say: &dyn Fn(&str),
    ) -> Result<Bundle, Failure> {
        let to = self.store.images().join(name);
        if to.exists() {
            return Err(Failure::new(Code::Exists, format!("image {name} exists")));
        }
        let ipsw = self.restore_image(how, say)?;
        let image = twin_vz::load(&ipsw).map_err(|e| Failure::new(Code::Engine, e.to_string()))?;
        say(&format!(
            "installing macOS {} ({})",
            image.version, image.build
        ));
        let model = image.hardware_model.clone().unwrap_or_default();
        let bundle = Bundle::for_install(
            STANDARD.encode(&model),
            STANDARD.encode(twin_vz::new_machine_id()),
            vm_store::random_mac()?,
            (how.cpus, how.memory_mib, how.display),
            (image.min_cpus, image.min_memory),
        );
        let tmp = self.store.images().join(format!(".installing-{name}"));
        let _ = fs::remove_dir_all(&tmp);
        let made =
            Self::install_into(&tmp, &bundle, &model, how.disk_gib, &ipsw, say).and_then(|()| {
                fs::rename(&tmp, &to).map_err(|e| engine("cannot put the image in place", e))
            });
        if made.is_err() {
            let _ = fs::remove_dir_all(&tmp);
        } else if how.ipsw.is_none() && !how.keep_ipsw {
            // The download is ours, and an installed image no longer needs it.
            if fs::remove_file(&ipsw).is_ok() {
                say(&format!(
                    "removed the downloaded restore image {}",
                    ipsw.display()
                ));
            }
        }
        made.map(|()| bundle)
    }

    fn install_into(
        dir: &Path,
        bundle: &Bundle,
        model: &[u8],
        disk_gib: u64,
        ipsw: &Path,
        say: &dyn Fn(&str),
    ) -> Result<(), Failure> {
        fs::create_dir_all(dir).map_err(|e| engine("cannot make the image's folder", e))?;
        fs::File::create(dir.join(DISK))
            .and_then(|f| f.set_len(disk_gib.saturating_mul(1 << 30)))
            .map_err(|e| engine("cannot make the disk", e))?;
        twin_vz::create_aux(&dir.join(AUX), model)
            .map_err(|e| Failure::new(Code::Engine, e.to_string()))?;
        crate::store::write_atomic(&dir.join(VM_JSON), bundle.to_json().as_bytes())?;
        let spec = vm_store::machine_spec(dir, bundle, false, Vec::new())?;
        let (tx, _rx) = channel();
        let machine = twin_vz::Machine::new(&spec, tx)
            .map_err(|e| Failure::new(Code::Engine, e.to_string()))?;
        let mut last = u64::MAX;
        machine
            .install(ipsw, |share| {
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a share of 0..1 as a percent"
                )]
                let pct = (share.clamp(0.0, 1.0) * 100.0) as u64;
                if pct != last {
                    last = pct;
                    say(&format!("installing: {pct}%"));
                }
            })
            .map_err(|e| Failure::new(Code::Engine, e.to_string()))
    }
}
