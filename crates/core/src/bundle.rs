//! A VM bundle's files, as values (docs/CONTRACT.md T12): `vm.json` says what the machine is,
//! `run.json` where a running one's screen and sockets are. A Tart VM's `config.json` reads into a
//! bundle too. The disk and auxiliary storage sit beside them; the adapters clone and run them.

use crate::code::{Code, Failure};
use serde::{Deserialize, Serialize};

/// The format version of `vm.json`.
pub const BUNDLE_VERSION: u32 = 1;

/// The display in pixels; 144 pixels per inch makes a Retina guest.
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

/// What a machine is: `vm.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Bundle {
    /// The format version.
    pub version: u32,
    /// The guest OS: `macos`.
    pub os: String,
    /// Virtual CPUs.
    pub cpus: u32,
    /// Memory in MiB.
    pub memory_mib: u64,
    /// The display.
    pub display: DisplaySize,
    /// The hardware model's data representation, base64.
    pub hardware_model: String,
    /// The machine identifier's data representation (the ECID), base64. The install was made
    /// for it, so clones keep it, as Tart's clones do; only the MAC changes.
    pub machine_id: String,
    /// The network card's MAC address; every clone has its own.
    pub mac: String,
}

fn bad(what: &str, why: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {why}"))
}

impl Bundle {
    /// A new macOS machine to install onto: `cpus` and `memory_mib` as asked, raised to what
    /// the restore image needs (`min_cpus`, `min_memory` in bytes); a 1920×1200 Retina display.
    #[must_use]
    pub fn for_install(
        hardware_model: String,
        machine_id: String,
        mac: String,
        (cpus, memory_mib): (u32, u64),
        (min_cpus, min_memory): (u32, u64),
    ) -> Self {
        let min_mib = min_memory.div_ceil(1024 * 1024);
        Self {
            version: BUNDLE_VERSION,
            os: "macos".into(),
            cpus: cpus.max(min_cpus).max(1),
            memory_mib: memory_mib.max(min_mib),
            display: DisplaySize {
                width: 1920,
                height: 1200,
                ppi: 144,
            },
            hardware_model,
            machine_id,
            mac,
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

    /// The same machine on another network card: a clone's. The machine identifier stays.
    #[must_use]
    pub fn with_mac(&self, mac: String) -> Self {
        Self {
            mac,
            ..self.clone()
        }
    }

    /// A bundle from a Tart VM's `config.json`: its hardware model, machine identifier and size,
    /// its display in points at 2x (a Retina guest), and a new MAC address.
    ///
    /// # Errors
    /// `engine` for text that is not a Tart config, `unsupported` for a Linux one.
    pub fn from_tart(config: &str, mac: String) -> Result<Self, Failure> {
        let c: TartConfig = serde_json::from_str(config).map_err(|e| bad("config.json", e))?;
        let (Some(model), Some(machine_id), "darwin") = (c.hardware_model, c.ecid, c.os.as_str())
        else {
            return Err(Failure::new(
                Code::Unsupported,
                "only macOS Tart VMs can be imported",
            ));
        };
        let d = c.display.unwrap_or(TartDisplay {
            width: 1024,
            height: 768,
        });
        Ok(Self {
            version: BUNDLE_VERSION,
            os: "macos".into(),
            cpus: c.cpu_count,
            memory_mib: c.memory_size / (1024 * 1024),
            display: DisplaySize {
                width: d.width.saturating_mul(2),
                height: d.height.saturating_mul(2),
                ppi: 144,
            },
            hardware_model: model,
            machine_id,
            mac,
        })
    }
}

/// The parts of a Tart `config.json` a bundle needs; the rest is not read.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TartConfig {
    os: String,
    cpu_count: u32,
    memory_size: u64,
    hardware_model: Option<String>,
    ecid: Option<String>,
    display: Option<TartDisplay>,
}

#[derive(Deserialize)]
struct TartDisplay {
    width: u32,
    height: u32,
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
