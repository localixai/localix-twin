//! A Tart VM's `config.json` read into a bundle (docs/CONTRACT.md T12): a macOS VM keeps its
//! hardware model and machine identifier, a Linux one is a generic machine whose `nvram.bin` is
//! the EFI variable store. Either way the clone gets a new MAC address.

use crate::bundle::{BUNDLE_VERSION, Bundle, DisplaySize, Platform, bad};
use crate::code::{Code, Failure};
use serde::Deserialize;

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

impl Bundle {
    /// A bundle from a Tart VM's `config.json`: a macOS VM's hardware model, machine identifier
    /// and size, its display in points at 2x (a Retina guest); a Linux VM's size and its display
    /// in pixels; and a new MAC address.
    ///
    /// # Errors
    /// `engine` for text that is not a Tart config, `unsupported` for another OS.
    pub fn from_tart(config: &str, mac: String) -> Result<Self, Failure> {
        let c: TartConfig = serde_json::from_str(config).map_err(|e| bad("config.json", e))?;
        let d = c.display.unwrap_or(TartDisplay {
            width: 1024,
            height: 768,
        });
        let (platform, display) = match (c.os.as_str(), c.hardware_model, c.ecid) {
            ("darwin", Some(hardware_model), Some(machine_id)) => (
                Platform::Mac {
                    hardware_model,
                    machine_id,
                },
                DisplaySize {
                    width: d.width.saturating_mul(2),
                    height: d.height.saturating_mul(2),
                    ppi: 144,
                },
            ),
            ("linux", _, _) => (
                Platform::Linux,
                DisplaySize {
                    width: d.width,
                    height: d.height,
                    ppi: DisplaySize::LINUX.ppi,
                },
            ),
            (os, _, _) => {
                return Err(Failure::new(
                    Code::Unsupported,
                    format!("a Tart VM of OS {os:?} cannot be imported: macOS or Linux"),
                ));
            }
        };
        Ok(Self {
            version: BUNDLE_VERSION,
            platform,
            cpus: c.cpu_count,
            memory_mib: c.memory_size / (1024 * 1024),
            display,
            mac,
        })
    }
}
