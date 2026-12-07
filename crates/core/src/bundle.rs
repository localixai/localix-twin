//! A VM bundle's files, as values (docs/CONTRACT.md T12): `vm.json` says what the machine is,
//! `run.json` where a running one's screen and sockets are. A Tart VM's `config.json` reads into a
//! bundle too (`bundle_tart`). The disk and auxiliary storage sit beside them; the adapters clone and run them.

use crate::code::{Code, Failure};
use crate::record::{EngineKind, Os};
use serde::{Deserialize, Serialize};

/// The format version of `vm.json`.
pub const BUNDLE_VERSION: u32 = 1;
/// The fewest processors a twin may have.
pub const MIN_CPUS: u32 = 2;
/// The least memory a twin may have, in MiB.
pub const MIN_MEMORY_MIB: u64 = 2048;

/// Pixels per inch when `--display` names none: a Retina laptop's, so macOS shows the display at
/// 2x.
pub const DEFAULT_PPI: u32 = 254;

/// A size asked for a twin: what is `None` stays as the source has it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Size {
    /// Processors.
    pub cpus: Option<u32>,
    /// Memory in MiB.
    pub memory_mib: Option<u64>,
    /// The display.
    pub display: Option<DisplaySize>,
}

/// The display in pixels; at 144 pixels per inch and more macOS treats it as Retina.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisplaySize {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Pixels per inch.
    pub ppi: u32,
}

impl DisplaySize {
    /// A new install's display (T12): a 14-inch laptop's, 1512x982 points at 2x, room for an app
    /// window and its margin.
    pub const INSTALL: Self = Self {
        width: 3024,
        height: 1964,
        ppi: DEFAULT_PPI,
    };

    /// A new Linux machine's display: 1280x800 pixels, read at 1x, so a screenshot is the screen
    /// itself. A virtio screen has no pixels per inch; the value is kept for the record.
    pub const LINUX: Self = Self {
        width: 1280,
        height: 800,
        ppi: 96,
    };

    /// A new Windows machine's display (T58): 2560x1600 pixels at Windows' 200 %.
    pub const WINDOWS: Self = Self {
        width: crate::win_request::DEFAULT_DISPLAY.0,
        height: crate::win_request::DEFAULT_DISPLAY.1,
        ppi: 192,
    };

    /// Reads `<width>x<height>[@<ppi>]`, at [`DEFAULT_PPI`] without `@`.
    ///
    /// # Errors
    /// `usage` for anything else, or a zero.
    pub fn parse(text: &str) -> Result<Self, Failure> {
        let bad = || {
            Failure::usage(format!(
                "display {text:?}: expected <width>x<height>[@ppi] in pixels, e.g. 3024x1964"
            ))
        };
        let (size, ppi) = match text.split_once('@') {
            Some((size, ppi)) => (size, Some(ppi)),
            None => (text, None),
        };
        let (w, h) = size.split_once('x').ok_or_else(bad)?;
        let n = |t: &str| t.parse::<u32>().ok().filter(|&v| v > 0).ok_or_else(bad);
        Ok(Self {
            width: n(w)?,
            height: n(h)?,
            ppi: ppi.map_or(Ok(DEFAULT_PPI), n)?,
        })
    }
}

/// What only one guest OS's machine carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Platform {
    /// macOS on Apple's Mac platform: bound to the hardware model and the machine identifier the
    /// install was made for. The auxiliary file is the Mac's auxiliary storage.
    Mac {
        /// The hardware model's data representation, base64.
        hardware_model: String,
        /// The machine identifier's data representation (the ECID), base64. The install was made
        /// for it, so clones keep it, as Tart's clones do; only the MAC changes.
        machine_id: String,
    },
    /// Linux on a generic arm64 machine, booted by EFI: the auxiliary file is the EFI variable
    /// store, as `nvram.bin` is in a Tart VM.
    Linux,
    /// Windows on QEMU's generic arm64 machine (§11): its disk is `disk.qcow2`, its firmware's
    /// variables `vars.fd`, beside the agent's token.
    Windows,
}

impl Platform {
    /// The guest OS this platform runs.
    #[must_use]
    pub const fn os(&self) -> Os {
        match self {
            Self::Mac { .. } => Os::Macos,
            Self::Linux => Os::Linux,
            Self::Windows => Os::Windows,
        }
    }

    /// The engine a machine of this platform runs on: the OS picks it (§1).
    #[must_use]
    pub const fn engine(&self) -> EngineKind {
        match self {
            Self::Mac { .. } | Self::Linux => EngineKind::Vz,
            Self::Windows => EngineKind::Qemu,
        }
    }
}

/// What a machine is: `vm.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "BundleJson", into = "BundleJson")]
pub struct Bundle {
    /// The format version.
    pub version: u32,
    /// The guest OS and what only its machine carries.
    pub platform: Platform,
    /// Virtual CPUs.
    pub cpus: u32,
    /// Memory in MiB.
    pub memory_mib: u64,
    /// The display.
    pub display: DisplaySize,
    /// The network card's MAC address; every clone has its own.
    pub mac: String,
}

/// `vm.json` as written: the platform's fields sit beside the rest, present for macOS only.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BundleJson {
    version: u32,
    os: String,
    cpus: u32,
    memory_mib: u64,
    display: DisplaySize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hardware_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    machine_id: Option<String>,
    mac: String,
}

impl TryFrom<BundleJson> for Bundle {
    type Error = String;

    fn try_from(j: BundleJson) -> Result<Self, String> {
        let platform = match (Os::parse(&j.os), j.hardware_model, j.machine_id) {
            (Ok(Os::Macos), Some(hardware_model), Some(machine_id)) => Platform::Mac {
                hardware_model,
                machine_id,
            },
            (Ok(Os::Linux), None, None) => Platform::Linux,
            (Ok(Os::Windows), None, None) => Platform::Windows,
            (Ok(Os::Macos), _, _) => {
                return Err("a macOS machine needs hardwareModel and machineId".into());
            }
            (Ok(Os::Linux | Os::Windows), _, _) => {
                return Err("only a macOS machine has a hardwareModel and a machineId".into());
            }
            (Err(e), _, _) => return Err(e.message),
        };
        Ok(Self {
            version: j.version,
            platform,
            cpus: j.cpus,
            memory_mib: j.memory_mib,
            display: j.display,
            mac: j.mac,
        })
    }
}

impl From<Bundle> for BundleJson {
    fn from(b: Bundle) -> Self {
        let os = b.os().as_str().into();
        let (hardware_model, machine_id) = match b.platform {
            Platform::Mac {
                hardware_model,
                machine_id,
            } => (Some(hardware_model), Some(machine_id)),
            Platform::Linux | Platform::Windows => (None, None),
        };
        Self {
            version: b.version,
            os,
            cpus: b.cpus,
            memory_mib: b.memory_mib,
            display: b.display,
            hardware_model,
            machine_id,
            mac: b.mac,
        }
    }
}

pub(crate) fn bad(what: &str, why: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {why}"))
}

impl Bundle {
    /// A new macOS machine to install onto: `cpus` and `memory_mib` as asked, raised to what
    /// the restore image needs (`min_cpus`, `min_memory` in bytes); `display`, or
    /// [`DisplaySize::INSTALL`].
    #[must_use]
    pub fn for_install(
        hardware_model: String,
        machine_id: String,
        mac: String,
        (cpus, memory_mib, display): (u32, u64, Option<DisplaySize>),
        (min_cpus, min_memory): (u32, u64),
    ) -> Self {
        let min_mib = min_memory.div_ceil(1024 * 1024);
        Self {
            version: BUNDLE_VERSION,
            platform: Platform::Mac {
                hardware_model,
                machine_id,
            },
            cpus: cpus.max(min_cpus).max(1),
            memory_mib: memory_mib.max(min_mib),
            display: display.unwrap_or(DisplaySize::INSTALL),
            mac,
        }
    }

    /// A new Linux machine: `cpus` and `memory_mib` as asked, at least [`MIN_CPUS`] and
    /// [`MIN_MEMORY_MIB`]; `display`, or [`DisplaySize::LINUX`].
    #[must_use]
    pub fn for_linux(
        mac: String,
        cpus: u32,
        memory_mib: u64,
        display: Option<DisplaySize>,
    ) -> Self {
        Self {
            version: BUNDLE_VERSION,
            platform: Platform::Linux,
            cpus: cpus.max(MIN_CPUS),
            memory_mib: memory_mib.max(MIN_MEMORY_MIB),
            display: display.unwrap_or(DisplaySize::LINUX),
            mac,
        }
    }

    /// A new Windows machine (T58): the contract's CPUs, memory and display at Windows' 200 %
    /// (192 ppi) unless `size` names them.
    ///
    /// # Errors
    /// `usage` below [`MIN_CPUS`] or [`MIN_MEMORY_MIB`].
    pub fn for_windows(mac: String, size: Size) -> Result<Self, Failure> {
        Self {
            version: BUNDLE_VERSION,
            platform: Platform::Windows,
            cpus: crate::win_request::DEFAULT_CPUS,
            memory_mib: crate::win_request::DEFAULT_MEMORY_MIB,
            display: DisplaySize::WINDOWS,
            mac,
        }
        .sized(size)
    }

    /// The guest OS.
    #[must_use]
    pub const fn os(&self) -> Os {
        self.platform.os()
    }

    /// Whether the auxiliary file is made by the machine's first boot (a Linux guest's EFI
    /// variable store) rather than before it (the Mac's auxiliary storage, made for the install).
    #[must_use]
    pub const fn aux_made_at_boot(&self) -> bool {
        match self.platform {
            Platform::Mac { .. } | Platform::Windows => false,
            Platform::Linux => true,
        }
    }

    /// Whether the machine can save its state (`down --suspend`): a Linux guest's USB pointer
    /// cannot be restored (the framework saves it, then refuses the restore as an invalid
    /// argument), so only a macOS guest can.
    #[must_use]
    pub const fn can_suspend(&self) -> bool {
        match self.platform {
            Platform::Mac { .. } | Platform::Windows => true,
            Platform::Linux => false,
        }
    }

    /// Reads `vm.json`.
    ///
    /// # Errors
    /// `engine` for text that is not a bundle of this version.
    pub fn from_json(text: &str) -> Result<Self, Failure> {
        let b: Self = serde_json::from_str(text).map_err(|e| bad("vm.json", e))?;
        if b.version != BUNDLE_VERSION {
            return Err(bad(
                "vm.json",
                format!("version {} is not {BUNDLE_VERSION}", b.version),
            ));
        }
        Ok(b)
    }

    /// `vm.json`'s text.
    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// The same machine with `size`'s processors, memory and display where it names them.
    ///
    /// # Errors
    /// `usage` below [`MIN_CPUS`] or [`MIN_MEMORY_MIB`].
    pub fn sized(&self, size: Size) -> Result<Self, Failure> {
        if let Some(c) = size.cpus.filter(|&c| c < MIN_CPUS) {
            return Err(Failure::usage(format!(
                "{c} processors: a twin needs at least {MIN_CPUS}"
            )));
        }
        if let Some(m) = size.memory_mib.filter(|&m| m < MIN_MEMORY_MIB) {
            return Err(Failure::usage(format!(
                "{m} MiB: a twin needs at least {MIN_MEMORY_MIB} MiB"
            )));
        }
        Ok(Self {
            cpus: size.cpus.unwrap_or(self.cpus),
            memory_mib: size.memory_mib.unwrap_or(self.memory_mib),
            display: size.display.unwrap_or(self.display),
            ..self.clone()
        })
    }

    /// The same machine on another network card: a clone's. The machine identifier stays.
    #[must_use]
    pub fn with_mac(&self, mac: String) -> Self {
        Self {
            mac,
            ..self.clone()
        }
    }
}

/// What a running machine's runner says: `run.json`, present while it runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunRecord {
    /// The runner's process.
    pub pid: i32,
    /// The screen: `vnc://:password@127.0.0.1:port`.
    pub screen: String,
    /// The agent's unix socket on the host.
    pub agent: String,
    /// Whether the machine can be suspended.
    pub suspendable: bool,
}

impl RunRecord {
    /// Reads `run.json`.
    ///
    /// # Errors
    /// `engine` for text that is not a run record.
    pub fn from_json(text: &str) -> Result<Self, Failure> {
        serde_json::from_str(text).map_err(|e| bad("run.json", e))
    }

    /// `run.json`'s text.
    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "bundle_tests.rs"]
mod tests;
