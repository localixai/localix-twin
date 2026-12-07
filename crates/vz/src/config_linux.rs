//! A Linux guest's part of a machine's configuration: the generic arm64 platform, booted by EFI
//! from the disk's own boot loader with the variable store in the bundle (made on the first boot),
//! one virtio screen of the spec's pixels, and a USB keyboard and a USB pointer that reads
//! absolute screen positions, as a VNC client sends them.

use crate::objc::{describe, file_url};
use crate::{MachineSpec, VzError};
use objc2::AllocAnyThread;
use objc2::rc::Retained;
use objc2_foundation::{NSArray, NSInteger};
use objc2_virtualization::{
    VZEFIBootLoader, VZEFIVariableStore, VZEFIVariableStoreInitializationOptions,
    VZGenericPlatformConfiguration, VZUSBKeyboardConfiguration,
    VZUSBScreenCoordinatePointingDeviceConfiguration, VZVirtioGraphicsDeviceConfiguration,
    VZVirtioGraphicsScanoutConfiguration, VZVirtualMachineConfiguration,
};
use std::path::Path;

fn int(n: u32) -> NSInteger {
    NSInteger::try_from(n).unwrap_or(NSInteger::MAX)
}

/// The EFI variable store at `path`, made when it is not there yet.
fn store(path: &Path) -> Result<Retained<VZEFIVariableStore>, VzError> {
    // SAFETY: a URL built here; the framework reads or creates the file it names.
    unsafe {
        if path.is_file() {
            return Ok(VZEFIVariableStore::initWithURL(
                VZEFIVariableStore::alloc(),
                &file_url(path),
            ));
        }
        VZEFIVariableStore::initCreatingVariableStoreAtURL_options_error(
            VZEFIVariableStore::alloc(),
            &file_url(path),
            VZEFIVariableStoreInitializationOptions(0),
        )
        .map_err(|e| {
            VzError::new(format!(
                "the EFI variable store {} cannot be made: {}",
                path.display(),
                describe(&e)
            ))
        })
    }
}

/// Fills in the Linux guest's platform, boot loader, screen, keyboard and pointer.
pub(crate) fn linux(
    c: &VZVirtualMachineConfiguration,
    spec: &MachineSpec,
    efi: &Path,
) -> Result<(), VzError> {
    let vars = store(efi)?;
    // SAFETY: values built here, alive across each call; the framework copies what it keeps.
    unsafe {
        c.setPlatform(&VZGenericPlatformConfiguration::new());
        let boot = VZEFIBootLoader::new();
        boot.setVariableStore(Some(&vars));
        c.setBootLoader(Some(&boot));
        let scanout = VZVirtioGraphicsScanoutConfiguration::initWithWidthInPixels_heightInPixels(
            VZVirtioGraphicsScanoutConfiguration::alloc(),
            int(spec.display.width),
            int(spec.display.height),
        );
        let gfx = VZVirtioGraphicsDeviceConfiguration::new();
        gfx.setScanouts(&NSArray::from_retained_slice(&[scanout]));
        c.setGraphicsDevices(&NSArray::from_retained_slice(&[Retained::into_super(gfx)]));
        c.setKeyboards(&NSArray::from_retained_slice(&[Retained::into_super(
            VZUSBKeyboardConfiguration::new(),
        )]));
        c.setPointingDevices(&NSArray::from_retained_slice(&[Retained::into_super(
            VZUSBScreenCoordinatePointingDeviceConfiguration::new(),
        )]));
    }
    Ok(())
}
