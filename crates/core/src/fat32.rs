//! A FAT32 disk image as a plan of writes (docs/CONTRACT.md T59): an MBR with one FAT32 partition
//! at 1 MiB holding a tree of folders and files, each in one run of clusters. The plan is bytes
//! for the boot sectors, the FATs and the folders, and references to the files' own bytes, so a
//! medium of gigabytes is described without reading them; writing it into a sparse file is the
//! adapters'. The same entries always give the same bytes.

use crate::code::{Code, Failure};
use crate::fat32_boot::{Geometry, boot_sectors, label_bytes, mbr};
use crate::fat32_name::{ShortName, long_entries, valid};
use std::collections::{BTreeMap, BTreeSet};

const SECTOR: u64 = 512;
/// The partition's first sector: 1 MiB, as disk tools align it.
pub const PARTITION_LBA: u64 = 2048;
const RESERVED: u64 = 32;
/// The fewest clusters a volume gets: below 65 525 it is read as FAT16, whatever its boot sector
/// says, so a small tree is given room up to a round number above that.
const MIN_CLUSTERS: u64 = 65_536;
/// Every entry's date, 2026-01-01, so the bytes depend on the entries alone.
const DOS_DATE: u16 = ((2026 - 1980) << 9) | (1 << 5) | 1;
const END_OF_CHAIN: u32 = 0x0FFF_FFFF;

/// One entry of the tree, its path `/`-separated from the root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Where it goes.
    pub path: String,
    /// `None` for a folder, else the file's size in bytes.
    pub size: Option<u64>,
}

/// What a write puts down.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    /// These bytes.
    Bytes(Vec<u8>),
    /// The whole file of entry `entry`, `len` bytes.
    File {
        /// Its index among the entries given.
        entry: usize,
        /// Its size.
        len: u64,
    },
}

/// The disk: its size and what goes where, by offset, never overlapping; the rest is zeros.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    /// The disk's size in bytes, whole MiB.
    pub size: u64,
    /// The writes.
    pub writes: Vec<(u64, Piece)>,
}

/// A folder: its children by upper-cased name, as FAT compares names.
#[derive(Default)]
struct Dir(BTreeMap<String, (String, Node)>);

enum Node {
    Dir(Dir),
    File { entry: usize, size: u64 },
}

fn refuse(why: String) -> Failure {
    Failure::new(Code::Engine, why)
}

/// Puts entry `i` into the tree, making the folders its path passes through.
fn insert(root: &mut Dir, i: usize, e: &Entry) -> Result<(), Failure> {
    let parts: Vec<&str> = e.path.split('/').filter(|p| !p.is_empty()).collect();
    let Some((last, folders)) = parts.split_last() else {
        return Err(refuse(format!("{:?} names no file or folder", e.path)));
    };
    let mut dir = root;
    for part in folders {
        valid(part)?;
        let (_, node) = dir
            .0
            .entry(part.to_uppercase())
            .or_insert_with(|| ((*part).into(), Node::Dir(Dir::default())));
        dir = match node {
            Node::Dir(d) => d,
            Node::File { .. } => return Err(refuse(format!("{:?} passes through a file", e.path))),
        };
    }
    valid(last)?;
    let node = match e.size {
        None => Node::Dir(Dir::default()),
        Some(size) if size <= u64::from(u32::MAX) => Node::File { entry: i, size },
        Some(_) => {
            return Err(refuse(format!(
                "{:?} is 4 GiB or more, more than FAT32 holds",
                e.path
            )));
        }
    };
    match dir.0.get(&last.to_uppercase()) {
        Some((name, Node::Dir(_))) if e.size.is_none() && name == last => Ok(()),
        Some((name, _)) => Err(refuse(format!(
            "{:?} and {name:?} are one name on FAT",
            e.path
        ))),
        None => {
            dir.0.insert(last.to_uppercase(), ((*last).into(), node));
            Ok(())
        }
    }
}

/// The 32-byte entries a folder holds, each child's 8.3 name given.
fn entry_count(dir: &Dir, root: bool) -> u64 {
    let own: u64 = dir
        .0
        .values()
        .map(|(name, _)| match ShortName::exact(name) {
            Some(_) => 1,
            None => 1 + u64::try_from(name.encode_utf16().count().div_ceil(13)).unwrap_or(20),
        })
        .sum();
    own + if root { 1 } else { 2 }
}

/// The clusters of `bytes` in clusters of `size`, at least `min`.
fn clusters_of(bytes: u64, size: u64, min: u64) -> u64 {
    bytes.div_ceil(size).max(min)
}

/// The clusters the whole tree takes in clusters of `size` bytes.
fn need(dir: &Dir, size: u64, root: bool) -> u64 {
    clusters_of(entry_count(dir, root) * 32, size, 1)
        + dir
            .0
            .values()
            .map(|(_, n)| match n {
                Node::Dir(d) => need(d, size, false),
                Node::File { size: bytes, .. } => clusters_of(*bytes, size, 0),
            })
            .sum::<u64>()
}

/// Where everything went.
#[derive(Default)]
struct Placed {
    label: [u8; 11],
    cluster_bytes: u64,
    next: u64,
    runs: Vec<(u64, u64)>,
    data: Vec<(u64, Piece)>,
}

impl Placed {
    /// A run of `n` clusters; `0` when `n` is 0, as an empty file has none.
    fn take(&mut self, n: u64) -> u64 {
        if n == 0 {
            return 0;
        }
        let start = self.next;
        self.next += n;
        self.runs.push((start, n));
        start
    }

    /// Writes folder `dir`, already given `own`, and gives its children their clusters.
    fn place(&mut self, dir: &Dir, own: u64, parent: u64) {
        let mut bytes: Vec<u8> = Vec::new();
        if own == 2 {
            bytes.extend_from_slice(&short_entry(&ShortName(self.label), 0x08, 0, 0));
        } else {
            bytes.extend_from_slice(&short_entry(&ShortName(*b".          "), 0x10, own, 0));
            bytes.extend_from_slice(&short_entry(&ShortName(*b"..         "), 0x10, parent, 0));
        }
        let mut taken: BTreeSet<[u8; 11]> = dir
            .0
            .values()
            .filter_map(|(n, _)| ShortName::exact(n))
            .map(|s| s.0)
            .collect();
        let mut folders = Vec::new();
        for (name, node) in dir.0.values() {
            let short = ShortName::exact(name).unwrap_or_else(|| ShortName::for_name(name, &taken));
            taken.insert(short.0);
            if ShortName::exact(name).is_none() {
                long_entries(name, &short)
                    .iter()
                    .for_each(|e| bytes.extend_from_slice(e));
            }
            let entry = match node {
                Node::Dir(d) => {
                    let first = self.take(clusters_of(
                        entry_count(d, false) * 32,
                        self.cluster_bytes,
                        1,
                    ));
                    folders.push((d, first));
                    short_entry(&short, 0x10, first, 0)
                }
                Node::File { entry, size } => {
                    let first = self.take(clusters_of(*size, self.cluster_bytes, 0));
                    if first != 0 {
                        self.data.push((
                            first,
                            Piece::File {
                                entry: *entry,
                                len: *size,
                            },
                        ));
                    }
                    short_entry(
                        &short,
                        0x20,
                        first,
                        u32::try_from(*size).unwrap_or(u32::MAX),
                    )
                }
            };
            bytes.extend_from_slice(&entry);
        }
        self.data.push((own, Piece::Bytes(bytes)));
        for (d, first) in folders {
            self.place(d, first, if own == 2 { 0 } else { own });
        }
    }

    /// Both FATs' bytes: the media marker, then each run chained to its end.
    fn fat(&self, clusters: u64) -> Vec<u8> {
        let mut table = vec![0x0FFF_FFF8u32, END_OF_CHAIN];
        table.resize(usize::try_from(clusters + 2).unwrap_or(0), 0);
        for (start, n) in &self.runs {
            for c in *start..start + n {
                let next = if c + 1 == start + n {
                    END_OF_CHAIN
                } else {
                    u32::try_from(c + 1).unwrap_or(END_OF_CHAIN)
                };
                if let Some(slot) = usize::try_from(c).ok().and_then(|c| table.get_mut(c)) {
                    *slot = next;
                }
            }
        }
        table.iter().flat_map(|v| v.to_le_bytes()).collect()
    }
}

/// An 8.3 entry: name, attributes, first cluster and size; the fixed date.
fn short_entry(name: &ShortName, attr: u8, cluster: u64, size: u32) -> [u8; 32] {
    let mut e = [0u8; 32];
    let c = u32::try_from(cluster).unwrap_or(0).to_le_bytes();
    let parts: [(usize, &[u8]); 7] = [
        (0, &name.0),
        (11, &[attr]),
        (16, &DOS_DATE.to_le_bytes()),
        (20, c.get(2..4).unwrap_or_default()),
        (24, &DOS_DATE.to_le_bytes()),
        (26, c.get(0..2).unwrap_or_default()),
        (28, &size.to_le_bytes()),
    ];
    for (at, b) in parts {
        if let Some(slot) = e.get_mut(at..at + b.len()) {
            slot.copy_from_slice(b);
        }
    }
    e
}

/// The plan of a disk holding `entries`, its volume labelled `label`.
///
/// # Errors
/// `engine` for a name FAT cannot hold, two names one in FAT's eyes, a path through a file, or a
/// file of 4 GiB or more.
pub fn layout(entries: &[Entry], label: &str) -> Result<Image, Failure> {
    let mut root = Dir::default();
    for (i, e) in entries.iter().enumerate() {
        insert(&mut root, i, e)?;
    }
    let spc = [64u64, 32, 16, 8, 4, 2, 1]
        .into_iter()
        .find(|s| need(&root, s * SECTOR, true) >= MIN_CLUSTERS)
        .unwrap_or(1);
    let mut placed = Placed {
        label: label_bytes(label),
        cluster_bytes: spc * SECTOR,
        next: 2,
        ..Placed::default()
    };
    let own = placed.take(clusters_of(entry_count(&root, true) * 32, spc * SECTOR, 1));
    placed.place(&root, own, 0);
    let used = placed.next - 2;
    let clusters = used.max(MIN_CLUSTERS);
    let fat_sectors = ((clusters + 2) * 4).div_ceil(SECTOR);
    let total = RESERVED + 2 * fat_sectors + clusters * spc;
    let big = |e: std::num::TryFromIntError| {
        refuse(format!("the volume is larger than FAT32 holds: {e}"))
    };
    let g = Geometry {
        cluster_sectors: u8::try_from(spc).map_err(big)?,
        reserved: u16::try_from(RESERVED).map_err(big)?,
        total: u32::try_from(total).map_err(big)?,
        fat_sectors: u32::try_from(fat_sectors).map_err(big)?,
        free: u32::try_from(clusters - used).map_err(big)?,
        next_free: u32::try_from(placed.next).map_err(big)?,
        hidden: u32::try_from(PARTITION_LBA).map_err(big)?,
    };
    let volume = PARTITION_LBA * SECTOR;
    let data_start = volume + (RESERVED + 2 * fat_sectors) * SECTOR;
    let mut writes = vec![(0, Piece::Bytes(mbr(&g)))];
    writes.extend(
        boot_sectors(&g, label)
            .into_iter()
            .map(|(s, b)| (volume + s * SECTOR, Piece::Bytes(b))),
    );
    let fat = placed.fat(clusters);
    for copy in 0..2 {
        writes.push((
            volume + (RESERVED + copy * fat_sectors) * SECTOR,
            Piece::Bytes(fat.clone()),
        ));
    }
    let cluster_bytes = spc * SECTOR;
    writes.extend(
        placed
            .data
            .into_iter()
            .map(|(c, p)| (data_start + (c - 2) * cluster_bytes, p)),
    );
    writes.sort_by_key(|(offset, _)| *offset);
    let size = (volume + total * SECTOR).div_ceil(1 << 20) << 20;
    Ok(Image { size, writes })
}

#[cfg(test)]
#[path = "fat32_tests.rs"]
mod tests;
