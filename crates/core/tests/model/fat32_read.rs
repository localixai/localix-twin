//! A FAT32 reader written from Microsoft's specification for the tests alone, apart from the
//! writer: what `fat32::layout` plans is read back through the MBR, the boot sector, the FAT
//! chains and the folders' long names, as a firmware or Windows would.

use std::collections::{BTreeMap, BTreeSet};
use twin_core::fat32::Piece;

/// A file's byte `i`, as the tests make every file of entry `entry`.
pub(crate) fn content(entry: usize, i: u64) -> u8 {
    u8::try_from((entry as u64 * 31 + i * 7 + 1) % 251).unwrap()
}

/// A disk as the plan describes it: zeros but for the writes.
pub(crate) struct Disk<'a>(pub(crate) &'a [(u64, Piece)]);

impl Disk<'_> {
    pub(crate) fn read(&self, offset: u64, len: u64) -> Vec<u8> {
        let mut out = vec![0u8; usize::try_from(len).unwrap()];
        for (at, piece) in self.0 {
            let (entry, size, bytes) = match piece {
                Piece::Bytes(b) => (None, b.len() as u64, Some(b)),
                Piece::File { entry, len } => (Some(*entry), *len, None),
            };
            let (from, to) = (offset.max(*at), (offset + len).min(at + size));
            for o in from..to {
                let i = o - at;
                out[usize::try_from(o - offset).unwrap()] = match (entry, bytes) {
                    (_, Some(b)) => b[usize::try_from(i).unwrap()],
                    (Some(e), None) => content(e, i),
                    (None, None) => 0,
                };
            }
        }
        out
    }

    fn u32_at(&self, offset: u64) -> u32 {
        u32::from_le_bytes(self.read(offset, 4).try_into().unwrap())
    }
}

/// What a read found: every path with `None` for a folder or the file's size and its first
/// cluster.
pub(crate) struct Volume<'a> {
    disk: Disk<'a>,
    bytes_per_sector: u64,
    cluster: u64,
    fat_at: u64,
    data_at: u64,
    pub(crate) clusters: u64,
    pub(crate) label: String,
}

pub(crate) fn open<'a>(writes: &'a [(u64, Piece)]) -> Volume<'a> {
    let disk = Disk(writes);
    let mbr = disk.read(0, 512);
    assert_eq!(
        (mbr[450], &mbr[510..]),
        (0x0C, &[0x55, 0xAA][..]),
        "an MBR with a FAT32 partition"
    );
    let start = u64::from(u32::from_le_bytes(mbr[454..458].try_into().unwrap())) * 512;
    let bs = disk.read(start, 512);
    let le16 = |i: usize| u64::from(u16::from_le_bytes(bs[i..i + 2].try_into().unwrap()));
    let le32 = |i: usize| u64::from(u32::from_le_bytes(bs[i..i + 4].try_into().unwrap()));
    let (bps, spc, reserved, fats, total, fat_size) = (
        le16(11),
        u64::from(bs[13]),
        le16(14),
        u64::from(bs[16]),
        le32(32),
        le32(36),
    );
    assert_eq!(
        (le16(17), le16(19), le16(22), le32(44)),
        (0, 0, 0, 2),
        "FAT32: no fixed root, root at cluster 2"
    );
    let data_sectors = total - reserved - fats * fat_size;
    let v = Volume {
        bytes_per_sector: bps,
        cluster: spc * bps,
        fat_at: start + reserved * bps,
        data_at: start + (reserved + fats * fat_size) * bps,
        clusters: data_sectors / spc,
        label: String::from_utf8_lossy(&bs[71..82]).trim_end().to_owned(),
        disk,
    };
    assert_eq!(disk_fat(&v, 0), disk_fat(&v, fat_size), "both FATs agree");
    v
}

fn disk_fat(v: &Volume<'_>, sectors_in: u64) -> Vec<u8> {
    v.disk.read(
        v.fat_at + sectors_in * v.bytes_per_sector,
        (v.clusters + 2) * 4,
    )
}

impl Volume<'_> {
    /// The clusters of the chain starting at `first`.
    pub(crate) fn chain(&self, first: u64) -> Vec<u64> {
        let mut out = Vec::new();
        let mut c = first;
        while (2..0x0FFF_FFF8).contains(&c) {
            assert!(out.len() as u64 <= self.clusters, "a chain that loops");
            out.push(c);
            c = u64::from(self.disk.u32_at(self.fat_at + c * 4) & 0x0FFF_FFFF);
        }
        out
    }

    fn cluster_bytes(&self, c: u64) -> Vec<u8> {
        self.disk
            .read(self.data_at + (c - 2) * self.cluster, self.cluster)
    }

    /// The first `len` bytes of the file whose chain starts at `first`.
    pub(crate) fn file(&self, first: u64, len: u64) -> Vec<u8> {
        let wanted = usize::try_from(len.div_ceil(self.cluster)).unwrap();
        let mut out: Vec<u8> = self
            .chain(first)
            .into_iter()
            .take(wanted)
            .flat_map(|c| self.cluster_bytes(c))
            .collect();
        out.truncate(usize::try_from(len).unwrap());
        out
    }

    /// Every path under the folder at `first`: `(None, cluster)` for a folder, `(Some(size), cluster)`
    /// for a file.
    pub(crate) fn walk(
        &self,
        first: u64,
        parent: u64,
        prefix: &str,
        out: &mut BTreeMap<String, (Option<u64>, u64)>,
    ) {
        let bytes: Vec<u8> = self
            .chain(first)
            .into_iter()
            .flat_map(|c| self.cluster_bytes(c))
            .collect();
        let mut long: Vec<(u8, u8, Vec<u16>)> = Vec::new();
        let mut shorts = BTreeSet::new();
        for e in bytes.chunks(32) {
            if e[0] == 0 {
                break;
            }
            if e[11] == 0x0F {
                let mut units = Vec::new();
                for r in [1..11, 14..26, 28..32] {
                    units.extend(e[r].chunks(2).map(|p| u16::from_le_bytes([p[0], p[1]])));
                }
                long.push((e[0], e[13], units));
                continue;
            }
            assert!(
                shorts.insert(e[0..11].to_vec()),
                "two entries with one 8.3 name"
            );
            let cluster = u64::from(u16::from_le_bytes([e[20], e[21]])) << 16
                | u64::from(u16::from_le_bytes([e[26], e[27]]));
            if e[11] & 0x08 != 0 {
                continue;
            }
            match &e[0..11] {
                b".          " => assert_eq!(cluster, first, "`.` is the folder itself"),
                b"..         " => assert_eq!(cluster, parent, "`..` is the parent, 0 for the root"),
                short => {
                    let name = std::mem::take(&mut long).pipe_name(short);
                    let path = format!("{prefix}{name}");
                    if e[11] & 0x10 != 0 {
                        out.insert(path.clone(), (None, cluster));
                        self.walk(
                            cluster,
                            if first == 2 { 0 } else { first },
                            &format!("{path}/"),
                            out,
                        );
                    } else {
                        let size = u64::from(u32::from_le_bytes(e[28..32].try_into().unwrap()));
                        out.insert(path, (Some(size), cluster));
                    }
                }
            }
        }
    }
}

trait LongName {
    fn pipe_name(self, short: &[u8]) -> String;
}

impl LongName for Vec<(u8, u8, Vec<u16>)> {
    /// The long name these entries carry for `short`, checked; else the 8.3 name itself.
    fn pipe_name(self, short: &[u8]) -> String {
        if self.is_empty() {
            let base = String::from_utf8_lossy(&short[..8]).trim_end().to_owned();
            let ext = String::from_utf8_lossy(&short[8..]).trim_end().to_owned();
            return if ext.is_empty() {
                base
            } else {
                format!("{base}.{ext}")
            };
        }
        let sum = short.iter().fold(0u8, |s, b| {
            ((s & 1) << 7).wrapping_add(s >> 1).wrapping_add(*b)
        });
        let n = self.len();
        let mut units = Vec::new();
        for (k, (seq, check, part)) in self.into_iter().rev().enumerate() {
            assert_eq!(check, sum, "a long name's checksum");
            assert_eq!(
                seq & 0x3F,
                u8::try_from(k + 1).unwrap(),
                "long-name parts in order"
            );
            assert_eq!(seq & 0x40 != 0, k + 1 == n, "the last part is marked");
            units.extend(part);
        }
        let end = units.iter().position(|u| *u == 0).unwrap_or(units.len());
        String::from_utf16(&units[..end]).unwrap()
    }
}
