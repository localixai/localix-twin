//! Installing macOS from Apple's restore image (an `.ipsw`): find the newest one this Mac
//! supports, read what machine it needs, make the auxiliary storage for it, and run the installer
//! on a machine built from a spec.

use crate::machine::{Done, Machine, OnQueue, error_of, finish, once};
use crate::objc::file_url;
use crate::{RestoreImage, Unloaded, VzError};
use block2::RcBlock;
use objc2::AllocAnyThread;
use objc2::rc::Retained;
use objc2_foundation::NSError;
use objc2_virtualization::{
    VZMacAuxiliaryStorage, VZMacAuxiliaryStorageInitializationOptions, VZMacHardwareModel,
    VZMacOSInstaller, VZMacOSRestoreImage,
};
use std::path::Path;
use std::sync::mpsc::channel;
use std::time::Duration;

/// How long Apple's catalogue and the image's reading may take.
const LOOKUP: Duration = Duration::from_secs(120);
/// How often the installer's progress is reported; the install takes about 20 minutes.
const TICK: Duration = Duration::from_secs(2);

fn describe(image: &VZMacOSRestoreImage) -> RestoreImage {
    // SAFETY: plain getters on an image the framework handed over.
    unsafe {
        let v = image.operatingSystemVersion();
        let version = if v.patchVersion > 0 {
            format!("{}.{}.{}", v.majorVersion, v.minorVersion, v.patchVersion)
        } else {
            format!("{}.{}", v.majorVersion, v.minorVersion)
        };
        let url = image
            .URL()
            .absoluteString()
            .map(|s| s.to_string())
            .unwrap_or_default();
        let mut out = RestoreImage {
            url,
            build: image.buildVersion().to_string(),
            version,
            supported: image.isSupported(),
            hardware_model: None,
            min_cpus: 0,
            min_memory: 0,
        };
        if let Some(req) = image.mostFeaturefulSupportedConfiguration() {
            out.hardware_model = Some(req.hardwareModel().dataRepresentation().to_vec());
            out.min_cpus = u32::try_from(req.minimumSupportedCPUCount()).unwrap_or(u32::MAX);
            out.min_memory = req.minimumSupportedMemorySize();
        }
        out
    }
}

type ImageBlock = RcBlock<dyn Fn(*mut VZMacOSRestoreImage, *mut NSError)>;

fn image_block(done: Done<RestoreImage>, what: &'static str) -> ImageBlock {
    RcBlock::new(move |image: *mut VZMacOSRestoreImage, err: *mut NSError| {
        // SAFETY: the framework passes null or a valid image for the duration of the callback.
        let r = match (unsafe { image.as_ref() }, error_of(err)) {
            (_, Some(e)) => Err(VzError::new(format!("{what}: {e}"))),
            (Some(image), None) => Ok(describe(image)),
            (None, None) => Err(VzError::new(format!("{what}: no image and no reason"))),
        };
        finish(&done, r);
    })
}

/// The newest restore image Apple offers for this Mac, from its catalogue (needs the network).
///
/// # Errors
/// When the catalogue cannot be reached or has nothing for this Mac.
pub fn latest() -> Result<RestoreImage, VzError> {
    let (tx, rx) = channel();
    let block = image_block(once(tx), "asking Apple for the newest macOS");
    // SAFETY: a class method; the block lives until the framework releases it.
    unsafe { VZMacOSRestoreImage::fetchLatestSupportedWithCompletionHandler(&block) };
    rx.recv_timeout(LOOKUP)
        .unwrap_or_else(|_| Err(VzError::new("Apple's catalogue did not answer")))
}

/// Reads a restore image file: its version and the machine it needs.
///
/// # Errors
/// When the file is not a restore image, or not one for this Mac.
pub fn load(path: &Path) -> Result<RestoreImage, Unloaded> {
    let (tx, rx) = channel();
    let block = image_block(once(tx), "reading the restore image");
    // SAFETY: a class method; the URL and block live across the call.
    unsafe { VZMacOSRestoreImage::loadFileURL_completionHandler(&file_url(path), &block) };
    let image = rx.recv_timeout(LOOKUP).map_or_else(
        |_| {
            let late = VzError::new("reading the restore image took too long");
            Err(Unloaded::Other(late))
        },
        |read| read.map_err(Unloaded::Unreadable),
    )?;
    if !image.supported || image.hardware_model.is_none() {
        return Err(Unloaded::Other(VzError::new(format!(
            "macOS {} ({}) cannot run on this Mac: use a newer restore image",
            image.version, image.build
        ))));
    }
    Ok(image)
}

/// Makes the auxiliary storage (the machine's NVRAM) at `path` for `hardware_model`.
///
/// # Errors
/// When the model cannot be read or the file cannot be made.
pub fn create_aux(path: &Path, hardware_model: &[u8]) -> Result<(), VzError> {
    // SAFETY: values built here, alive across each call.
    unsafe {
        let model = VZMacHardwareModel::initWithDataRepresentation(
            VZMacHardwareModel::alloc(),
            &crate::objc::data(hardware_model),
        )
        .ok_or_else(|| VzError::new("the restore image's hardware model cannot be read"))?;
        VZMacAuxiliaryStorage::initCreatingStorageAtURL_hardwareModel_options_error(
            VZMacAuxiliaryStorage::alloc(),
            &file_url(path),
            &model,
            VZMacAuxiliaryStorageInitializationOptions::AllowOverwrite,
        )
        .map(|_| ())
        .map_err(|e| {
            VzError::new(format!(
                "making the auxiliary storage: {}",
                crate::objc::describe(&e)
            ))
        })
    }
}

impl Machine {
    /// Installs macOS from the restore image at `ipsw` onto this machine's disk, calling
    /// `progress` with the share done (0 to 1) every few seconds; the machine is stopped after.
    ///
    /// # Errors
    /// The installer's, as for a disk too small or an image for another Mac.
    pub fn install(&self, ipsw: &Path, mut progress: impl FnMut(f64)) -> Result<(), VzError> {
        let (tx, rx) = channel();
        let done = once(tx);
        let url = OnQueue(file_url(ipsw));
        let mut kept: Option<OnQueue<Retained<VZMacOSInstaller>>> = None;
        {
            let (slot, d, url) = (&mut kept, done, &url);
            self.on_queue(move |vm| {
                // SAFETY: on the machine's queue, where the installer must be made and run.
                let installer = unsafe {
                    VZMacOSInstaller::initWithVirtualMachine_restoreImageURL(
                        VZMacOSInstaller::alloc(),
                        vm,
                        &url.0,
                    )
                };
                let block = RcBlock::new(move |err: *mut NSError| {
                    finish(
                        &d,
                        error_of(err)
                            .map_or(Ok(()), |e| Err(VzError::new(format!("installing: {e}")))),
                    );
                });
                // SAFETY: on the machine's queue; the block lives until the framework drops it.
                unsafe { installer.installWithCompletionHandler(&block) };
                *slot = Some(OnQueue(installer));
            });
        }
        let installer = kept.ok_or_else(|| VzError::new("the installer was not made"))?;
        loop {
            match rx.recv_timeout(TICK) {
                Ok(r) => {
                    progress(1.0);
                    return r;
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    // SAFETY: NSProgress is thread-safe to read.
                    progress(unsafe { installer.0.progress() }.fractionCompleted());
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(VzError::new("the installer ended without an answer"));
                }
            }
        }
    }
}
