//! The sectors that make a disk a FAT32 disk (docs/CONTRACT.md T59): the MBR with its one
//! partition, and the volume's boot sector and FSInfo sector, each with its backup, laid out as
//! Microsoft's FAT specification says. Numbers in, sectors out.

/// The volume's shape, as its boot sector states it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geometry {
    /// Sectors a cluster.
    pub cluster_sectors: u8,
    /// Reserved sectors before the first FAT.
    pub reserved: u16,
    /// The volume's sectors.
    pub total: u32,
    /// Sectors of one FAT.
    pub fat_sectors: u32,
    /// Clusters free.
    pub free: u32,
    /// The first free cluster.
    pub next_free: u32,
    /// Sectors before the volume on the disk.
    pub hidden: u32,
}

/// The volume serial number: fixed, so the same entries give the same bytes.
const VOLUME_ID: u32 = 0x5457_494E;

fn put(b: &mut [u8], at: usize, bytes: &[u8]) {
    if let Some(slot) = b.get_mut(at..at + bytes.len()) {
        slot.copy_from_slice(bytes);
    }
}

/// The MBR: one partition of type 0x0C (FAT32, addressed by LBA) at `hidden`, `total` sectors.
#[must_use]
pub fn mbr(g: &Geometry) -> Vec<u8> {
    let mut b = vec![0u8; 512];
    put(&mut b, 440, &VOLUME_ID.to_le_bytes());
    let entry = 446;
    put(
        &mut b,
        entry + 1,
        &[0xFE, 0xFF, 0xFF, 0x0C, 0xFE, 0xFF, 0xFF],
    );
    put(&mut b, entry + 8, &g.hidden.to_le_bytes());
    put(&mut b, entry + 12, &g.total.to_le_bytes());
    put(&mut b, 510, &[0x55, 0xAA]);
    b
}

/// A label as a boot sector stores it: eleven upper-case bytes, space-padded.
#[must_use]
pub fn label_bytes(label: &str) -> [u8; 11] {
    let mut l = [b' '; 11];
    for (d, c) in l.iter_mut().zip(label.bytes()) {
        *d = if c.is_ascii_alphanumeric() {
            c.to_ascii_uppercase()
        } else {
            b'_'
        };
    }
    l
}

/// The boot sector and the FSInfo sector, at sectors 0 and 1 of the volume and again at 6 and 7.
#[must_use]
pub fn boot_sectors(g: &Geometry, label: &str) -> Vec<(u64, Vec<u8>)> {
    let mut boot = vec![0u8; 512];
    put(&mut boot, 0, &[0xEB, 0x58, 0x90]);
    put(&mut boot, 3, b"MSWIN4.1");
    put(&mut boot, 11, &512u16.to_le_bytes());
    put(&mut boot, 13, &[g.cluster_sectors]);
    put(&mut boot, 14, &g.reserved.to_le_bytes());
    put(&mut boot, 16, &[2]);
    put(&mut boot, 21, &[0xF8]);
    put(&mut boot, 24, &63u16.to_le_bytes());
    put(&mut boot, 26, &255u16.to_le_bytes());
    put(&mut boot, 28, &g.hidden.to_le_bytes());
    put(&mut boot, 32, &g.total.to_le_bytes());
    put(&mut boot, 36, &g.fat_sectors.to_le_bytes());
    put(&mut boot, 44, &2u32.to_le_bytes());
    put(&mut boot, 48, &1u16.to_le_bytes());
    put(&mut boot, 50, &6u16.to_le_bytes());
    put(&mut boot, 64, &[0x80, 0, 0x29]);
    put(&mut boot, 67, &VOLUME_ID.to_le_bytes());
    put(&mut boot, 71, &label_bytes(label));
    put(&mut boot, 82, b"FAT32   ");
    put(&mut boot, 510, &[0x55, 0xAA]);
    let mut info = vec![0u8; 512];
    put(&mut info, 0, &0x4161_5252u32.to_le_bytes());
    put(&mut info, 484, &0x6141_7272u32.to_le_bytes());
    put(&mut info, 488, &g.free.to_le_bytes());
    put(&mut info, 492, &g.next_free.to_le_bytes());
    put(&mut info, 508, &0xAA55_0000u32.to_le_bytes());
    vec![(0, boot.clone()), (1, info.clone()), (6, boot), (7, info)]
}
