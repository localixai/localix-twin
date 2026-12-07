//! The plan of a Windows install medium (docs/CONTRACT.md T59), read from the source's WIM
//! description (`wimlib-imagex info --xml`): which of its images become the medium's tree and
//! `sources/boot.wim` (uncompressed, Setup's flagged `--boot`), the one edition asked for left as
//! index 1 of the install image by deleting the others without recompressing, kept whole or split
//! into parts FAT32 can hold, and where the answer file, the drivers and the agent go. Running the
//! steps is the adapters'; every path here is relative to the medium's root.

use crate::code::{Code, Failure};
use crate::win_request::Edition;

/// The largest file FAT32 holds.
pub const FAT32_MAX_FILE: u64 = 0xFFFF_FFFF;
/// The size of each part of a split install image, in MiB: well under 4 GiB.
pub const PART_MIB: u64 = 3800;
/// The medium's volume label.
pub const LABEL: &str = "TWINSETUP";

/// The virtio drivers the medium carries: name, and its folder on the virtio-win disc.
pub const DRIVERS: &[(&str, &str)] = &[
    ("NetKVM", "NetKVM/w11/ARM64"),
    ("viostor", "viostor/w11/ARM64"),
    ("vioserial", "vioserial/w11/ARM64"),
    ("Balloon", "Balloon/w11/ARM64"),
    ("viogpudo", "viogpudo/2k25/ARM64"),
];
/// Those Setup itself needs: the disk it installs onto, and the network.
const SETUP_DRIVERS: &[&str] = &["viostor", "NetKVM"];

/// Whether FAT32 holds a file of `size` bytes.
#[must_use]
pub const fn fits_fat32(size: u64) -> bool {
    size <= FAT32_MAX_FILE
}

/// What the medium is made from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The catalog's ESD: index 1 the medium's tree, 2 Windows PE, 3 Setup, then the editions.
    Esd,
    /// An Arm64 ISO: its files are the tree, `sources/install.wim` the editions.
    Iso,
}

/// One image of a WIM.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WimImage {
    /// Its index, from 1.
    pub index: u32,
    /// Its `EDITIONID`, empty for setup images.
    pub edition_id: String,
}

/// One step of making the medium.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// The ESD's image `index` applied as the medium's tree.
    ApplyTree {
        /// The image.
        index: u32,
    },
    /// The ISO's files copied as the tree, all but `except`.
    ExtractIso {
        /// The install image, which is planned apart.
        except: String,
    },
    /// The ESD's image `index` added to `sources/boot.wim`, uncompressed.
    ExportBoot {
        /// The image.
        index: u32,
        /// Whether it is the one Windows PE boots.
        boot: bool,
    },
    /// The install image cloned from the cache into the work folder, which the next steps change.
    CloneInstall,
    /// An image deleted from the clone without recompressing (`--soft`).
    DeleteImage {
        /// The image.
        index: u32,
    },
    /// The clone moved onto the medium whole.
    KeepInstall {
        /// Where.
        to: String,
    },
    /// The clone split into parts of `part_mib`.
    SplitInstall {
        /// The first part; the next ones are numbered from 2.
        to: String,
        /// Each part's size in MiB.
        part_mib: u64,
    },
    /// The answer file (T60).
    AnswerFile {
        /// Where.
        to: String,
    },
    /// A driver's folder copied from the virtio-win disc.
    Driver {
        /// Its folder on the disc.
        from: String,
        /// Its folder on the medium.
        to: String,
    },
    /// The agent for Windows (T64).
    Agent {
        /// Where.
        to: String,
    },
}

/// Reads a WIM's images.
///
/// # Errors
/// `engine` for text that is no WIM description or an image without a sound index.
pub fn images(info_xml: &str) -> Result<Vec<WimImage>, Failure> {
    let bad = |why: String| Failure::new(Code::Engine, format!("the WIM's description: {why}"));
    let doc = roxmltree::Document::parse(info_xml).map_err(|e| bad(e.to_string()))?;
    if !doc.root_element().has_tag_name("WIM") {
        return Err(bad("no WIM".into()));
    }
    doc.root_element()
        .children()
        .filter(|n| n.has_tag_name("IMAGE"))
        .map(|n| {
            let index = n
                .attribute("INDEX")
                .and_then(|i| i.parse::<u32>().ok())
                .filter(|i| *i > 0)
                .ok_or_else(|| bad("an image without an index".into()))?;
            let edition_id = n
                .children()
                .find(|c| c.has_tag_name("WINDOWS"))
                .and_then(|w| w.children().find(|c| c.has_tag_name("EDITIONID")))
                .and_then(|e| e.text())
                .unwrap_or_default()
                .trim()
                .to_owned();
            Ok(WimImage { index, edition_id })
        })
        .collect()
}

/// The steps that make the medium of `edition` from `source`, whose install image is `size`
/// bytes and described by `info_xml`.
///
/// # Errors
/// `engine` for a description that is no WIM, or an ESD without its three setup images; `usage`
/// for an edition the image lacks, naming those it has.
pub fn plan(
    source: &Source,
    info_xml: &str,
    edition: Edition,
    size: u64,
) -> Result<Vec<Step>, Failure> {
    let all = images(info_xml)?;
    let first_edition = match source {
        Source::Esd => 4,
        Source::Iso => 1,
    };
    let mut steps = match source {
        Source::Esd => {
            if !(1..=3).all(|i| all.iter().any(|w| w.index == i)) {
                return Err(Failure::new(
                    Code::Engine,
                    "the ESD lacks its three setup images",
                ));
            }
            vec![
                Step::ApplyTree { index: 1 },
                Step::ExportBoot {
                    index: 2,
                    boot: false,
                },
                Step::ExportBoot {
                    index: 3,
                    boot: true,
                },
            ]
        }
        Source::Iso => vec![Step::ExtractIso {
            except: "sources/install.wim".into(),
        }],
    };
    let editions: Vec<&WimImage> = all.iter().filter(|w| w.index >= first_edition).collect();
    let Some(chosen) = editions
        .iter()
        .find(|w| w.edition_id == edition.edition_id())
    else {
        return Err(missing(edition, &editions));
    };
    steps.push(Step::CloneInstall);
    let mut others: Vec<u32> = all
        .iter()
        .map(|w| w.index)
        .filter(|i| *i != chosen.index)
        .collect();
    others.sort_unstable_by(|a, b| b.cmp(a));
    steps.extend(others.into_iter().map(|index| Step::DeleteImage { index }));
    steps.push(if fits_fat32(size) {
        let ext = match source {
            Source::Esd => "esd",
            Source::Iso => "wim",
        };
        Step::KeepInstall {
            to: format!("sources/install.{ext}"),
        }
    } else {
        Step::SplitInstall {
            to: "sources/install.swm".into(),
            part_mib: PART_MIB,
        }
    });
    steps.push(Step::AnswerFile {
        to: "Autounattend.xml".into(),
    });
    for (name, from) in DRIVERS {
        if SETUP_DRIVERS.contains(name) {
            steps.push(Step::Driver {
                from: (*from).into(),
                to: format!("$WinPEDriver$/{name}"),
            });
        }
        steps.push(Step::Driver {
            from: (*from).into(),
            to: format!("sources/$OEM$/$$/Drivers/{name}"),
        });
    }
    steps.push(Step::Agent {
        to: "sources/$OEM$/$1/Program Files/localix-twin/twin.exe".into(),
    });
    Ok(steps)
}

/// The failure for an edition the image lacks, naming the editions it has by their words.
fn missing(edition: Edition, there: &[&WimImage]) -> Failure {
    let mut words: Vec<&str> = there
        .iter()
        .filter_map(|w| {
            [Edition::Home, Edition::Pro, Edition::Education]
                .into_iter()
                .find(|e| e.edition_id() == w.edition_id)
                .map(Edition::as_str)
        })
        .collect();
    words.sort_unstable();
    words.dedup();
    Failure::usage(format!(
        "the image has no {} edition; it has {}",
        edition.as_str(),
        words.join(", ")
    ))
}

#[cfg(test)]
#[path = "win_media_tests.rs"]
mod tests;
