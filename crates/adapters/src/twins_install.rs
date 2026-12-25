//! Installing macOS into a new image from Apple's restore image (docs/CONTRACT.md T12): the newest
//! one for this Mac is downloaded into the cache once (resumed when cut), read, and installed onto
//! a fresh machine; the image appears only when the install finished. Unless a bare one is wanted,
//! it is then made ready (`twins_prepare`).

use crate::clock::now;
use crate::image_bare::{Asked, named};
use crate::image_making::Hold;
use crate::restore_cache::{self, Cached, beside, sized};
use crate::twins::Twins;
use crate::twins_prepare::Prepare;
use crate::vm_store::{self, AUX, DISK, VM_JSON};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::channel;
use std::time::Duration;
use twin_core::bundle::{Bundle, INSTALL_CPUS, INSTALL_MEMORY_MIB, Size};
use twin_core::code::{Code, Failure};
use twin_core::name::TwinName;
use twin_core::record::Os;
use twin_vz::Unloaded;

/// The disk a new macOS image gets unless told, in GiB.
const DEFAULT_DISK_GIB: u64 = 64;

/// What to install and on what machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Install {
    /// A restore image on disk; none means the newest Apple offers for this Mac.
    pub ipsw: Option<PathBuf>,
    /// The disk's size in GiB (a sparse file: it takes only what the guest writes); 64 when none.
    pub disk_gib: Option<u64>,
    /// Virtual CPUs and memory, raised to what the image needs, and the display;
    /// [`INSTALL_CPUS`], [`INSTALL_MEMORY_MIB`] and a 14-inch laptop's when none (T12).
    pub size: Size,
    /// Keep a restore image this install downloaded (about 18 GB) in the cache for the next one.
    /// One named with `ipsw` is the person's and always stays.
    pub keep_ipsw: bool,
}

fn engine(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {e}"))
}

/// Downloads `url` to `to`, resuming a cut download, through the system's curl. `hold` is the lock
/// of `to`'s folder: a curl that outlives this process keeps it, so no second one writes the file.
pub(crate) fn download(
    url: &str,
    to: &Path,
    hold: &Hold,
    say: &dyn Fn(&str),
) -> Result<(), Failure> {
    let part = beside(to, ".part");
    say(&format!("downloading {url}"));
    let status = Command::new("/usr/bin/curl")
        .args(["--fail", "--location", "--retry", "3", "--continue-at", "-"])
        .arg("--output")
        .arg(&part)
        .arg(url)
        .stdin(hold.share()?)
        .status()
        .map_err(|e| engine("cannot run curl", e))?;
    if !status.success() {
        let stays = sized(&part).map_or_else(String::new, |what| format!(" {what}"));
        return Err(Failure::new(
            Code::Engine,
            format!("downloading {url} failed ({status}); run again to resume{stays}"),
        ));
    }
    fs::rename(&part, to).map_err(|e| engine("cannot keep the download", e))
}

impl Twins {
    /// The newest restore image for this Mac, downloaded into the cache unless it is there.
    fn restore_image(&self, keep: bool, say: &dyn Fn(&str)) -> Result<Cached, Failure> {
        let latest = twin_vz::latest().map_err(|e| Failure::new(Code::Engine, e.to_string()))?;
        say(&format!(
            "newest macOS for this Mac: {} ({})",
            latest.version, latest.build
        ));
        let dir = self.store.cache().join("ipsw");
        restore_cache::fetch(&dir, (&latest.build, &latest.url), keep, say)
    }

    /// Installs macOS into new image `name`: made ready as `ready` says (T43) through the bare
    /// image `<name>-bare`, gone on from when an earlier install left it; or, without `ready`, the
    /// bare image itself. The machine lives on the main queue, so this runs from the process's
    /// main thread (see `twin_vz::run_on_main`); `say` hears the progress. Answers the bare
    /// image's bundle and how long making it ready took.
    ///
    /// # Errors
    /// `invalid_name`, `exists`, `engine` for a download, an image for another Mac, or the
    /// installer's own failure; then as `image_prepare`, `<name>-bare` staying.
    pub fn image_install_from_main(
        home: PathBuf,
        name: &str,
        how: Install,
        ready: Option<&Prepare>,
        say: impl Fn(&str) + Clone + Send + Sync + 'static,
    ) -> Result<(Bundle, Duration), Failure> {
        let hear = say.clone();
        let mut twins = Self::new(home.clone());
        let asked = how.clone();
        let install = move |to: String, on_the_way: bool| {
            twin_vz::run_on_main(move || Self::new(home).image_install(&to, &how, on_the_way, &say))
                .map_err(|e| Failure::new(Code::Engine, e.to_string()))?
        };
        let name = TwinName::parse(name)?.as_str().to_owned();
        let Some(ready) = ready else {
            return install(name, false).map(|b| (b, Duration::ZERO));
        };
        let hear: &mut dyn FnMut(&str) = &mut |l| hear(l);
        let _making = twins.making_new(&name, hear)?;
        let into = format!("{name}-bare");
        let kept = Asked {
            disk_gib: asked.disk_gib,
            ipsw: asked.ipsw.as_deref(),
        };
        let mut ready = *ready;
        let bundle = if let Some(b) = twins.bare_left(&name, Os::Macos, kept, hear)? {
            ready.cpus = asked.size.raised().cpus;
            b
        } else {
            install(into.clone(), true)?
        };
        let started = now();
        let made = twins.image_prepare(&name, &into, &ready, &mut |l| {
            hear(&format!("prepare: {l}"));
        });
        twins.end_bare(&name, made, hear)?;
        Ok((bundle, started.elapsed()))
    }

    fn image_install(
        &mut self,
        name: &str,
        how: &Install,
        on_the_way: bool,
        say: &dyn Fn(&str),
    ) -> Result<Bundle, Failure> {
        let (_making, to) = self.making_new(name, &mut |l| say(l))?;
        if let Some(ipsw) = &how.ipsw {
            let image =
                twin_vz::load(ipsw).map_err(|e| Failure::new(Code::Engine, e.why().to_string()))?;
            return self.install_image(&to, how, (ipsw, &image), on_the_way, say);
        }
        let cached = self.restore_image(how.keep_ipsw, say)?;
        let image = twin_vz::load(cached.path()).map_err(|e| match e {
            Unloaded::Unreadable(why) => cached.unreadable(&why.to_string(), say),
            Unloaded::Other(why) => cached.stays(Failure::new(Code::Engine, why.to_string())),
        })?;
        let bundle = self
            .install_image(&to, how, (cached.path(), &image), on_the_way, say)
            .map_err(|e| cached.stays(e))?;
        cached.installed(say);
        Ok(bundle)
    }

    /// Installs the restore image `(file, what it says)` as the image in the new folder `to`.
    fn install_image(
        &self,
        to: &Path,
        how: &Install,
        (ipsw, image): (&Path, &twin_vz::RestoreImage),
        on_the_way: bool,
        say: &dyn Fn(&str),
    ) -> Result<Bundle, Failure> {
        say(&format!(
            "installing macOS {} ({})",
            image.version, image.build
        ));
        let model = image.hardware_model.clone().unwrap_or_default();
        let bundle = Bundle::for_install(
            STANDARD.encode(&model),
            STANDARD.encode(twin_vz::new_machine_id()),
            vm_store::random_mac()?,
            (
                how.size.cpus.unwrap_or(INSTALL_CPUS),
                how.size.memory_mib.unwrap_or(INSTALL_MEMORY_MIB),
                how.size.display,
            ),
            (image.min_cpus, image.min_memory),
        );
        let made_from = on_the_way.then(|| how.ipsw.as_deref().map_or_else(String::new, named));
        let disk_gib = how.disk_gib.unwrap_or(DEFAULT_DISK_GIB);
        self.grow(to, made_from.as_deref(), |tmp| {
            Self::install_into(tmp, &bundle, &model, disk_gib, ipsw, say)
        })?;
        Ok(bundle)
    }

    fn install_into(
        dir: &Path,
        bundle: &Bundle,
        model: &[u8],
        disk_gib: u64,
        ipsw: &Path,
        say: &dyn Fn(&str),
    ) -> Result<(), Failure> {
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
