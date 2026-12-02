//! A `VZVirtualMachineConfiguration` from a [`MachineSpec`]: Apple silicon's Mac platform, its boot
//! loader, one Retina-capable display, the Mac keyboard and trackpad (both save with the machine),
//! a virtio disk, NAT networking, one vsock device, a sound card with one output stream and no host
//! sink (the guest expects one; nothing reaches the host's speakers or microphone), and shared
//! folders and an entropy device unless the machine must be suspendable.

use crate::objc::{data, describe, file_url, string};
use crate::{MachineSpec, VzError};
use objc2::AllocAnyThread;
use objc2::rc::Retained;
use objc2_foundation::{NSArray, NSDictionary, NSInteger, NSString};
use objc2_virtualization::{
    VZDiskImageStorageDeviceAttachment, VZMACAddress, VZMacAuxiliaryStorage,
    VZMacGraphicsDeviceConfiguration, VZMacGraphicsDisplayConfiguration, VZMacHardwareModel,
    VZMacKeyboardConfiguration, VZMacMachineIdentifier, VZMacOSBootLoader,
    VZMacPlatformConfiguration, VZMacTrackpadConfiguration, VZMultipleDirectoryShare,
    VZNATNetworkDeviceAttachment, VZSharedDirectory, VZSpiceAgentPortAttachment,
    VZVirtioBlockDeviceConfiguration, VZVirtioConsoleDeviceConfiguration,
    VZVirtioConsolePortConfiguration, VZVirtioEntropyDeviceConfiguration,
    VZVirtioFileSystemDeviceConfiguration, VZVirtioNetworkDeviceConfiguration,
    VZVirtioSocketDeviceConfiguration, VZVirtioSoundDeviceConfiguration,
    VZVirtioSoundDeviceOutputStreamConfiguration, VZVirtualMachine, VZVirtualMachineConfiguration,
};

/// Whether this Mac can run virtual machines.
#[must_use]
pub fn supported() -> bool {
    // SAFETY: a class method with no arguments.
    unsafe { VZVirtualMachine::isSupported() }
}

/// A fresh machine identifier, as its data representation: each clone needs its own.
#[must_use]
pub fn new_machine_id() -> Vec<u8> {
    // SAFETY: creating an identifier and reading its data takes no arguments.
    unsafe { VZMacMachineIdentifier::new().dataRepresentation().to_vec() }
}

fn int(n: u32) -> NSInteger {
    NSInteger::try_from(n).unwrap_or(NSInteger::MAX)
}

fn platform(spec: &MachineSpec) -> Result<Retained<VZMacPlatformConfiguration>, VzError> {
    // SAFETY: every call takes values built here and alive for the call; the framework copies
    // what it keeps.
    unsafe {
        let model = VZMacHardwareModel::initWithDataRepresentation(
            VZMacHardwareModel::alloc(),
            &data(&spec.hardware_model),
        )
        .ok_or_else(|| VzError::new("the hardware model in the bundle cannot be read"))?;
        if !model.isSupported() {
            return Err(VzError::new(
                "this Mac's macOS cannot run the bundle's hardware model: update macOS",
            ));
        }
        let id = VZMacMachineIdentifier::initWithDataRepresentation(
            VZMacMachineIdentifier::alloc(),
            &data(&spec.machine_id),
        )
        .ok_or_else(|| VzError::new("the machine identifier in the bundle cannot be read"))?;
        let aux = VZMacAuxiliaryStorage::initWithURL(
            VZMacAuxiliaryStorage::alloc(),
            &file_url(&spec.aux),
        );
        let p = VZMacPlatformConfiguration::new();
        p.setHardwareModel(&model);
        p.setMachineIdentifier(&id);
        p.setAuxiliaryStorage(Some(&aux));
        Ok(p)
    }
}

/// The configuration, validated, and checked for saving when the spec asks.
///
/// # Errors
/// What the framework says is wrong with it.
pub(crate) fn configuration(
    spec: &MachineSpec,
) -> Result<Retained<VZVirtualMachineConfiguration>, VzError> {
    let p = platform(spec)?;
    // SAFETY: as in `platform`: values built here, alive across each call.
    unsafe {
        let c = VZVirtualMachineConfiguration::new();
        c.setPlatform(&p);
        c.setBootLoader(Some(&VZMacOSBootLoader::new()));
        c.setCPUCount(usize::try_from(spec.cpus).unwrap_or(1));
        c.setMemorySize(spec.memory);
        let d = spec.display;
        let display =
            VZMacGraphicsDisplayConfiguration::initWithWidthInPixels_heightInPixels_pixelsPerInch(
                VZMacGraphicsDisplayConfiguration::alloc(),
                int(d.width),
                int(d.height),
                int(d.ppi),
            );
        let gfx = VZMacGraphicsDeviceConfiguration::new();
        gfx.setDisplays(&NSArray::from_retained_slice(&[display]));
        c.setGraphicsDevices(&NSArray::from_retained_slice(&[Retained::into_super(gfx)]));
        c.setKeyboards(&NSArray::from_retained_slice(&[Retained::into_super(
            VZMacKeyboardConfiguration::new(),
        )]));
        c.setPointingDevices(&NSArray::from_retained_slice(&[Retained::into_super(
            VZMacTrackpadConfiguration::new(),
        )]));
        let disk = VZDiskImageStorageDeviceAttachment::initWithURL_readOnly_error(
            VZDiskImageStorageDeviceAttachment::alloc(),
            &file_url(&spec.disk),
            false,
        )
        .map_err(|e| VzError::new(format!("the disk cannot be attached: {}", describe(&e))))?;
        let block = VZVirtioBlockDeviceConfiguration::initWithAttachment(
            VZVirtioBlockDeviceConfiguration::alloc(),
            &disk,
        );
        c.setStorageDevices(&NSArray::from_retained_slice(&[Retained::into_super(
            block,
        )]));
        let mac = VZMACAddress::initWithString(VZMACAddress::alloc(), &string(&spec.mac))
            .ok_or_else(|| VzError::new(format!("{:?} is not a MAC address", spec.mac)))?;
        let net = VZVirtioNetworkDeviceConfiguration::new();
        net.setAttachment(Some(&VZNATNetworkDeviceAttachment::new()));
        net.setMACAddress(&mac);
        c.setNetworkDevices(&NSArray::from_retained_slice(&[Retained::into_super(net)]));
        c.setSocketDevices(&NSArray::from_retained_slice(&[Retained::into_super(
            VZVirtioSocketDeviceConfiguration::new(),
        )]));
        c.setConsoleDevices(&NSArray::from_retained_slice(&[Retained::into_super(
            console(),
        )]));
        let sound = VZVirtioSoundDeviceConfiguration::new();
        sound.setStreams(&NSArray::from_retained_slice(&[Retained::into_super(
            VZVirtioSoundDeviceOutputStreamConfiguration::new(),
        )]));
        c.setAudioDevices(&NSArray::from_retained_slice(&[Retained::into_super(
            sound,
        )]));
        if !spec.suspendable {
            c.setEntropyDevices(&NSArray::from_retained_slice(&[Retained::into_super(
                VZVirtioEntropyDeviceConfiguration::new(),
            )]));
        }
        if !spec.shares.is_empty() && !spec.suspendable {
            c.setDirectorySharingDevices(&NSArray::from_retained_slice(&[Retained::into_super(
                shares(spec),
            )]));
        }
        c.validateWithError().map_err(|e| {
            let why = describe(&e);
            let hint = if why.contains("com.apple.security.virtualization") {
                " (a build drops the signature: run scripts/sign on the twin binary)"
            } else {
                ""
            };
            VzError::new(format!("the machine is not valid: {why}{hint}"))
        })?;
        if spec.suspendable {
            c.validateSaveRestoreSupportWithError().map_err(|e| {
                VzError::new(format!("the machine cannot be suspended: {}", describe(&e)))
            })?;
        }
        Ok(c)
    }
}

/// A virtio console with the SPICE agent's port: the guest's clipboard agent talks to it.
fn console() -> Retained<VZVirtioConsoleDeviceConfiguration> {
    // SAFETY: values built here, alive across each call; port 0 exists in a new device.
    unsafe {
        let spice = VZSpiceAgentPortAttachment::new();
        spice.setSharesClipboard(true);
        let port = VZVirtioConsolePortConfiguration::new();
        port.setName(Some(&VZSpiceAgentPortAttachment::spiceAgentPortName()));
        port.setAttachment(Some(&spice));
        let dev = VZVirtioConsoleDeviceConfiguration::new();
        dev.ports().setObject_atIndexedSubscript(Some(&port), 0);
        dev
    }
}

fn shares(spec: &MachineSpec) -> Retained<VZVirtioFileSystemDeviceConfiguration> {
    let names: Vec<Retained<NSString>> = spec.shares.iter().map(|s| string(&s.name)).collect();
    // SAFETY: values built here, alive across each call.
    unsafe {
        let dirs: Vec<Retained<VZSharedDirectory>> = spec
            .shares
            .iter()
            .map(|s| {
                VZSharedDirectory::initWithURL_readOnly(
                    VZSharedDirectory::alloc(),
                    &file_url(&s.path),
                    s.read_only,
                )
            })
            .collect();
        let keys: Vec<&NSString> = names.iter().map(|n| &**n).collect();
        let dict = NSDictionary::from_retained_objects(&keys, &dirs);
        let share =
            VZMultipleDirectoryShare::initWithDirectories(VZMultipleDirectoryShare::alloc(), &dict);
        let fs = VZVirtioFileSystemDeviceConfiguration::initWithTag(
            VZVirtioFileSystemDeviceConfiguration::alloc(),
            &VZVirtioFileSystemDeviceConfiguration::macOSGuestAutomountTag(),
        );
        fs.setShare(Some(&share));
        fs
    }
}
