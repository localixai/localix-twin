//! The FAT32 plan's shape; that every tree reads back is a property in `tests/model/fat32.rs`.

use super::{Entry, Image, Piece, layout};
use crate::code::Code;

fn file(path: &str, size: u64) -> Entry {
    Entry {
        path: path.into(),
        size: Some(size),
    }
}

/// The bytes the plan puts at `offset`, when a byte write covers them.
fn at(img: &Image, offset: u64, len: usize) -> Vec<u8> {
    img.writes
        .iter()
        .find_map(|(o, p)| match p {
            Piece::Bytes(b) if *o <= offset && offset + len as u64 <= *o + b.len() as u64 => {
                let from = usize::try_from(offset - o).unwrap();
                Some(b[from..from + len].to_vec())
            }
            Piece::Bytes(_) | Piece::File { .. } => None,
        })
        .unwrap_or_default()
}

fn medium() -> Vec<Entry> {
    vec![
        file("efi/boot/bootaa64.efi", 1_500_000),
        file("sources/boot.wim", 900_000_000),
        file("sources/install.swm", 3_984_588_800),
        file("sources/install2.swm", 600_000_000),
        file("Autounattend.xml", 9_000),
        Entry {
            path: "$WinPEDriver$/viostor".into(),
            size: None,
        },
        file("setup.exe", 0),
    ]
}

#[test]
fn the_disk_has_one_fat32_partition_at_1_mib() {
    let img = layout(&medium(), "TWINSETUP").unwrap();
    assert_eq!(img.size % (1 << 20), 0);
    let mbr = at(&img, 0, 512);
    assert_eq!(
        (mbr[450], &mbr[454..458], &mbr[510..512]),
        (0x0C, &2048u32.to_le_bytes()[..], &[0x55, 0xAA][..])
    );
    let boot = at(&img, 1 << 20, 512);
    assert_eq!(&boot[82..90], b"FAT32   ");
    assert_eq!(&boot[71..82], b"TWINSETUP  ");
    assert_eq!(boot[13], 64, "32 KiB clusters for a medium of gigabytes");
    assert_eq!(
        at(&img, (1 << 20) + 6 * 512, 512),
        boot,
        "the backup boot sector"
    );
}

#[test]
fn a_medium_of_gigabytes_is_planned_without_its_files_bytes() {
    let img = layout(&medium(), "TWINSETUP").unwrap();
    let bytes: usize = img
        .writes
        .iter()
        .map(|(_, p)| if let Piece::Bytes(b) = p { b.len() } else { 0 })
        .sum();
    assert!(bytes < 2 << 20, "{bytes} bytes of metadata");
    let files: Vec<usize> = img
        .writes
        .iter()
        .filter_map(|(_, p)| {
            if let Piece::File { entry, .. } = p {
                Some(*entry)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(files.len(), 5, "an empty file takes no cluster: {files:?}");
    assert!(
        img.writes.windows(2).all(|w| w[0].0 < w[1].0),
        "sorted, by offset"
    );
}

#[test]
fn the_same_entries_give_the_same_plan() {
    assert_eq!(
        layout(&medium(), "TWINSETUP"),
        layout(&medium(), "TWINSETUP")
    );
}

#[test]
fn a_small_tree_still_gets_a_volume_read_as_fat32() {
    let img = layout(&[file("a.txt", 10)], "T").unwrap();
    let boot = at(&img, 1 << 20, 512);
    let spc = u64::from(boot[13]);
    let total = u64::from(u32::from_le_bytes(boot[32..36].try_into().unwrap()));
    let fat = u64::from(u32::from_le_bytes(boot[36..40].try_into().unwrap()));
    let clusters = (total - 32 - 2 * fat) / spc;
    assert!(clusters >= 65_525, "{clusters}");
}

#[test]
fn names_one_in_fats_eyes_a_path_through_a_file_or_a_4_gib_file_are_engine() {
    for bad in [
        vec![file("Setup.exe", 1), file("SETUP.EXE", 1)],
        vec![file("a", 1), file("a/b", 1)],
        vec![file("big.wim", 1 << 32)],
        vec![file("a:b", 1)],
        vec![file("", 1)],
    ] {
        assert_eq!(
            layout(&bad, "T").map_err(|e| e.code),
            Err(Code::Engine),
            "{bad:?}"
        );
    }
}

#[test]
fn a_folder_named_again_or_implied_is_one_folder() {
    let entries = vec![
        Entry {
            path: "sources".into(),
            size: None,
        },
        file("sources/x", 1),
        Entry {
            path: "sources".into(),
            size: None,
        },
    ];
    assert!(layout(&entries, "T").is_ok());
}
