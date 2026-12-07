//! `twin image install --os linux` (docs/CONTRACT.md T54), its first half: Ubuntu's cloud image
//! downloaded into the cache once and checked against its pinned SHA-256, written out as the raw
//! disk, and a seed disk beside it (cloud-init's `user-data` and `meta-data`, `seed.sh` and the
//! Linux agent) that the first boot reads. The result is a bare image, never started;
//! `twins_linux_prepare` makes it ready.

use crate::disk_qcow2;
use crate::twins::Twins;
use crate::twins_install::download;
use crate::vm_store::{self, DISK, SEED, VM_JSON};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use twin_core::bundle::{Bundle, DisplaySize};
use twin_core::code::{Code, Failure};
use twin_core::linux_image::{self, CloudImage, SEED_LABEL, UBUNTU};

const USER_DATA: &str = include_str!("../../../images/linux/user-data");
const SEED_SH: &str = include_str!("../../../images/linux/seed.sh");

/// What a new Linux image is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinuxInstall {
    /// The disk's size in GiB (a sparse file: it takes only what the guest writes).
    pub disk_gib: u64,
    /// Virtual CPUs.
    pub cpus: u32,
    /// Memory in MiB.
    pub memory_mib: u64,
    /// The display; [`DisplaySize::LINUX`] when none.
    pub display: Option<DisplaySize>,
    /// The agent to put in (`linux-arm64`); found beside this `twin` when none (T54).
    pub agent: Option<String>,
}

fn engine(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {e}"))
}

fn run(program: &str, args: &[&std::ffi::OsStr]) -> Result<String, Failure> {
    let out = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| engine(&format!("cannot run {program}"), e))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(engine(
            &format!("{program} failed"),
            String::from_utf8_lossy(&out.stderr).trim(),
        ))
    }
}

/// The cloud image in the cache, downloaded when missing; a file whose digest is not the pinned
/// one is removed, so the next run downloads it again.
fn cloud_image(cache: &Path, image: &CloudImage, say: &dyn Fn(&str)) -> Result<PathBuf, Failure> {
    let dir = cache.join("linux");
    fs::create_dir_all(&dir).map_err(|e| engine("cannot make the cache", e))?;
    let file = dir.join(image.file);
    if !file.is_file() {
        say(&format!("downloading {}", image.name));
        download(image.url, &file, say)?;
    }
    let sum = run(
        "/usr/bin/shasum",
        &["-a".as_ref(), "256".as_ref(), file.as_os_str()],
    )?;
    if !linux_image::digest_matches(&sum, image.sha256) {
        let _ = fs::remove_file(&file);
        return Err(engine(
            "the download is not the published image",
            format!(
                "its SHA-256 is not {}; run again to download it again",
                image.sha256
            ),
        ));
    }
    say(&format!("{} checked against its SHA-256", image.name));
    Ok(file)
}

impl LinuxInstall {
    /// The settings `create --os linux` makes its first image with: a 32 GiB disk, 4 CPUs,
    /// 4096 MiB and the Linux display; `agent` as the app was told.
    #[must_use]
    pub fn standard(agent: Option<String>) -> Self {
        Self {
            disk_gib: linux_image::DEFAULT_DISK_GIB,
            cpus: 4,
            memory_mib: 4096,
            display: None,
            agent,
        }
    }
}

/// The seed disk: an ISO 9660 volume with Joliet names, labelled for cloud-init.
fn seed_disk(dir: &Path, image: &str, agent: &Path) -> Result<(), Failure> {
    let files = dir.join(".seed");
    let _ = fs::remove_dir_all(&files);
    fs::create_dir_all(&files).map_err(|e| engine("cannot make the seed", e))?;
    let put = |name: &str, bytes: &[u8]| {
        fs::write(files.join(name), bytes).map_err(|e| engine(&format!("cannot write {name}"), e))
    };
    put("user-data", USER_DATA.as_bytes())?;
    put("meta-data", linux_image::meta_data(image).as_bytes())?;
    put("seed.sh", SEED_SH.as_bytes())?;
    fs::copy(agent, files.join("twin")).map_err(|e| engine("cannot copy the Linux agent", e))?;
    let iso = dir.join(SEED);
    let made = run(
        "/usr/bin/hdiutil",
        &[
            "makehybrid".as_ref(),
            "-quiet".as_ref(),
            "-o".as_ref(),
            iso.as_os_str(),
            files.as_os_str(),
            "-iso".as_ref(),
            "-joliet".as_ref(),
            "-default-volume-name".as_ref(),
            SEED_LABEL.as_ref(),
        ],
    );
    let _ = fs::remove_dir_all(&files);
    made.map(drop)
}

impl Twins {
    /// Makes the bare Linux image `name`: the cloud image's disk, `vm.json` and the seed disk.
    /// It appears only once whole.
    ///
    /// # Errors
    /// `exists`, `engine` for a download, a digest, the disk or the seed.
    pub fn image_install_linux_bare(
        &self,
        name: &str,
        how: &LinuxInstall,
        say: &dyn Fn(&str),
    ) -> Result<Bundle, Failure> {
        let to = self.store.images().join(name);
        if to.exists() {
            return Err(Failure::new(Code::Exists, format!("image {name} exists")));
        }
        // Found before the download, so a missing agent costs no 230 MB.
        let agent = crate::guest_bin::linux_agent(how.agent.as_deref())?;
        let source = cloud_image(&self.store.cache(), &UBUNTU, say)?;
        let bundle = Bundle::for_linux(
            vm_store::random_mac()?,
            how.cpus,
            how.memory_mib,
            how.display,
        );
        let tmp = self.store.images().join(format!(".installing-{name}"));
        let _ = fs::remove_dir_all(&tmp);
        let made = (|| {
            fs::create_dir_all(&tmp).map_err(|e| engine("cannot make the image's folder", e))?;
            disk_qcow2::to_raw(&source, &tmp.join(DISK), how.disk_gib << 30, say)?;
            seed_disk(&tmp, name, &agent)?;
            crate::store::write_atomic(&tmp.join(VM_JSON), bundle.to_json().as_bytes())?;
            fs::rename(&tmp, &to).map_err(|e| engine("cannot put the image in place", e))
        })();
        if made.is_err() {
            let _ = fs::remove_dir_all(&tmp);
        }
        made.map(|()| bundle)
    }
}
