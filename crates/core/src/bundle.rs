//! A VM bundle's files, as values (docs/CONTRACT.md T12): `vm.json` says what the machine is,
//! `run.json` where a running one's screen and sockets are. A Tart VM's `config.json` reads into a
//! bundle too. The disk and auxiliary storage sit beside them; the adapters clone and run them.

use crate::code::{Code, Failure};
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
            os: "macos".into(),
            cpus: cpus.max(min_cpus).max(1),
            memory_mib: memory_mib.max(min_mib),
            display: display.unwrap_or(DisplaySize::INSTALL),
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
