//! What a machine is made of, as plain values: the caller fills it from its bundle on disk.

use std::path::PathBuf;

/// The display in pixels; 144 pixels per inch makes a Retina guest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Display {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Pixels per inch.
    pub ppi: u32,
}

/// A host folder the guest sees under `/Volumes/My Shared Files/<name>` (macOS) or
/// `/mnt/shared/<name>` (Linux).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Share {
    /// The folder's name in the guest.
    pub name: String,
    /// The folder on the host.
    pub path: PathBuf,
    /// Whether the guest may only read it.
    pub read_only: bool,
}

/// What boots the machine and what only that guest's platform carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Platform {
    /// macOS on Apple's Mac platform, by its own boot loader.
    Mac {
        /// The auxiliary storage (NVRAM).
        aux: PathBuf,
        /// `VZMacHardwareModel`'s data representation.
        hardware_model: Vec<u8>,
        /// `VZMacMachineIdentifier`'s data representation.
        machine_id: Vec<u8>,
    },
    /// Linux on a generic arm64 machine, by EFI.
    Linux {
        /// The EFI variable store, made on the first boot when missing.
        efi: PathBuf,
    },
}

/// A machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineSpec {
    /// Virtual CPUs.
    pub cpus: u32,
    /// Memory in bytes.
    pub memory: u64,
    /// The one display.
    pub display: Display,
    /// The boot disk image (raw).
    pub disk: PathBuf,
    /// Disk images the guest reads after the boot disk, read-only (a first boot's seed).
    pub extra_disks: Vec<PathBuf>,
    /// The guest's platform.
    pub platform: Platform,
    /// The network card's MAC address, `aa:bb:cc:dd:ee:ff`.
    pub mac: String,
    /// Shared folders.
    pub shares: Vec<Share>,
    /// Whether the machine must be able to save its state (`suspend`): this leaves out the
    /// devices the framework cannot save, shared folders among them.
    pub suspendable: bool,
}

/// A restore image as Apple's catalogue or the file describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RestoreImage {
    /// Where it is: an `https://` address from the catalogue, or a `file://` one.
    pub url: String,
    /// The build, as `24G90`.
    pub build: String,
    /// The version, as `15.6.1`.
    pub version: String,
    /// Whether this Mac can run what it installs.
    pub supported: bool,
    /// The newest machine it can make, when it is a file that was read: `VZMacHardwareModel`'s data.
    pub hardware_model: Option<Vec<u8>>,
    /// The fewest CPUs that machine takes.
    pub min_cpus: u32,
    /// The least memory, in bytes.
    pub min_memory: u64,
}
