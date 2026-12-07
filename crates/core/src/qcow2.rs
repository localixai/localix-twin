//! The qcow2 disk format as values (docs/CONTRACT.md T54): the header, and what each guest cluster
//! is from its L1 and L2 entries, so the adapters can write a published cloud image out as the raw
//! disk the Virtualization framework boots. Only what such images use is read: versions 2 and 3,
//! no encryption, no backing file, no external data file, zlib compression. All numbers are big
//! endian, as the format says.

use crate::code::{Code, Failure};

/// The magic at the start of every qcow2 file: `QFI\xfb`.
pub const MAGIC: [u8; 4] = *b"QFI\xfb";
/// How many bytes of the header [`Header::parse`] needs.
pub const HEADER_BYTES: usize = 112;

/// Bits of an L1 or L2 entry that hold a cluster's offset in the file.
const OFFSET_MASK: u64 = 0x00ff_ffff_ffff_fe00;
/// An L2 entry's flag for a compressed cluster.
const COMPRESSED: u64 = 1 << 62;
/// An L2 entry's flag for a cluster that reads as zeros (version 3).
const ZERO: u64 = 1;

/// A qcow2 image's header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    /// 2 or 3.
    pub version: u32,
    /// A cluster is `1 << cluster_bits` bytes.
    pub cluster_bits: u32,
    /// The guest disk's size in bytes.
    pub size: u64,
    /// Entries in the L1 table.
    pub l1_size: u32,
    /// Where the L1 table starts in the file.
    pub l1_offset: u64,
}

/// What one guest cluster holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cluster {
    /// Nothing was written: it reads as zeros.
    Zero,
    /// Stored as is, a whole cluster at this file offset.
    Data(u64),
    /// Stored deflated (raw deflate, no zlib header): `len` bytes at this file offset, at most.
    Compressed {
        /// Where the compressed bytes start.
        offset: u64,
        /// How many bytes to read; the stream may end before.
        len: u64,
    },
}

fn bad(why: impl std::fmt::Display) -> Failure {
    Failure::new(
        Code::Engine,
        format!("not a qcow2 image this can read: {why}"),
    )
}

fn be32(b: &[u8], at: usize) -> u32 {
    let mut x = [0u8; 4];
    if let Some(s) = b.get(at..at + 4) {
        x.copy_from_slice(s);
    }
    u32::from_be_bytes(x)
}

fn be64(b: &[u8], at: usize) -> u64 {
    let mut x = [0u8; 8];
    if let Some(s) = b.get(at..at + 8) {
        x.copy_from_slice(s);
    }
    u64::from_be_bytes(x)
}

/// Reads big-endian 64-bit table entries.
#[must_use]
pub fn entries(bytes: &[u8]) -> Vec<u64> {
    bytes
        .as_chunks::<8>()
        .0
        .iter()
        .map(|c| u64::from_be_bytes(*c))
        .collect()
}

impl Header {
    /// Reads the header from the file's first [`HEADER_BYTES`] bytes (a version 2 header needs
    /// only 72).
    ///
    /// # Errors
    /// `engine` for another format, or a feature this reader does not follow.
    pub fn parse(b: &[u8]) -> Result<Self, Failure> {
        if b.get(..4) != Some(&MAGIC[..]) {
            return Err(bad("no qcow2 magic"));
        }
        let version = be32(b, 4);
        if !(2..=3).contains(&version) || b.len() < if version == 2 { 72 } else { 104 } {
            return Err(bad(format!("version {version}, or a short header")));
        }
        if be64(b, 8) != 0 {
            return Err(bad("it has a backing file"));
        }
        let cluster_bits = be32(b, 20);
        if !(9..=21).contains(&cluster_bits) {
            return Err(bad(format!("cluster bits {cluster_bits}")));
        }
        if be32(b, 32) != 0 {
            return Err(bad("it is encrypted"));
        }
        if version == 3 {
            // Bit 0 (dirty) and bit 1 (corrupt) are only a state; any other feature changes how
            // clusters are read: an external data file, a compression type, extended L2 entries.
            let incompatible = be64(b, 72);
            if incompatible & !0b11 != 0 {
                return Err(bad(format!("incompatible features {incompatible:#x}")));
            }
        }
        Ok(Self {
            version,
            cluster_bits,
            size: be64(b, 24),
            l1_size: be32(b, 36),
            l1_offset: be64(b, 40),
        })
    }

    /// Bytes in a cluster.
    #[must_use]
    pub const fn cluster_size(&self) -> u64 {
        1 << self.cluster_bits
    }

    /// Entries in an L2 table: a cluster of 8-byte entries.
    #[must_use]
    pub const fn l2_entries(&self) -> u64 {
        self.cluster_size() / 8
    }

    /// Bytes of guest disk one L1 entry covers.
    #[must_use]
    pub const fn l1_span(&self) -> u64 {
        self.l2_entries() * self.cluster_size()
    }

    /// The L1 table's length in bytes.
    #[must_use]
    pub const fn l1_bytes(&self) -> u64 {
        self.l1_size as u64 * 8
    }

    /// Where an L1 entry's L2 table is in the file, or `None` when the range it covers was never
    /// written.
    #[must_use]
    pub const fn l2_offset(entry: u64) -> Option<u64> {
        match entry & OFFSET_MASK {
            0 => None,
            o => Some(o),
        }
    }

    /// What an L2 entry says of its cluster.
    #[must_use]
    pub const fn cluster(&self, entry: u64) -> Cluster {
        if entry & COMPRESSED != 0 {
            // The offset takes the low `62 - (cluster_bits - 8)` bits, the count of further
            // 512-byte sectors the rest (spec, "Compressed Clusters Descriptor").
            let x = 62 - (self.cluster_bits - 8);
            let offset = entry & ((1 << x) - 1);
            let sectors = ((entry >> x) & ((1 << (self.cluster_bits - 8)) - 1)) + 1;
            let len = sectors * 512 - (offset & 511);
            return Cluster::Compressed { offset, len };
        }
        let offset = entry & OFFSET_MASK;
        if offset == 0 || (self.version == 3 && entry & ZERO != 0) {
            Cluster::Zero
        } else {
            Cluster::Data(offset)
        }
    }
}

#[cfg(test)]
#[path = "qcow2_tests.rs"]
mod tests;
