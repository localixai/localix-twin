//! LS-EVID-3: any tree `fat32::layout` plans reads back, through an independent reader, as the
//! same folders and files with the same bytes (T59).

use super::fat32_read::{content, open};
use proptest::prelude::*;
use std::collections::BTreeMap;
use twin_core::fat32::{Entry, layout};

/// Folder names, distinct in any case: upper-case 8.3, lower case, long, with spaces, not ASCII.
const FOLDERS: &[&str] = &[
    "EFI",
    "boot",
    "sources",
    "$OEM$",
    "$WinPEDriver$",
    "Program Files",
    "ünïcode",
    "a-folder-name-longer-than-thirteen-units",
];
/// File names, distinct in any case and from the folders (each holds a dot).
const FILES: &[&str] = &[
    "setup.exe",
    "bootaa64.efi",
    "Autounattend.xml",
    "README.TXT",
    "x.y.z",
    "Ωmega.txt",
    "name with spaces.txt",
    "install.swm",
    "install2.swm",
    "install3.swm",
    "install4.swm",
    "install5.swm",
    "install6.swm",
    "install7.swm",
    "install8.swm",
    "install9.swm",
    "install10.swm",
    "install11.swm",
];

fn entries() -> impl Strategy<Value = Vec<Entry>> {
    let file = (
        prop::collection::vec(0..FOLDERS.len(), 0..3),
        0..FILES.len(),
        0u64..70_000,
    )
        .prop_map(|(dirs, f, size)| (dirs, Some((f, size))));
    let folder = prop::collection::vec(0..FOLDERS.len(), 1..3).prop_map(|dirs| (dirs, None));
    let big = prop::option::weighted(0.2, 2_500_000_000u64..4_000_000_000);
    (
        prop::collection::vec(prop_oneof![3 => file, 1 => folder], 0..24),
        big,
    )
        .prop_map(|(items, big)| {
            let mut seen = BTreeMap::new();
            for (dirs, leaf) in items {
                let mut path: Vec<&str> = dirs.iter().map(|d| FOLDERS[*d]).collect();
                if let Some((f, _)) = leaf {
                    path.push(FILES[f]);
                }
                seen.entry(path.join("/"))
                    .or_insert_with(|| leaf.map(|(_, size)| size));
            }
            if let Some(size) = big {
                seen.entry("sources/install.esd".into())
                    .or_insert(Some(size));
            }
            seen.into_iter()
                .map(|(path, size)| Entry { path, size })
                .collect()
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn every_tree_reads_back_as_written(entries in entries()) {
        let img = layout(&entries, "TWINSETUP").unwrap();
        let volume = open(&img.writes);
        prop_assert!(volume.clusters >= 65_525, "{} clusters is FAT16", volume.clusters);
        prop_assert_eq!(&volume.label, "TWINSETUP");
        let mut found = BTreeMap::new();
        volume.walk(2, 0, "", &mut found);
        let mut want: BTreeMap<String, Option<u64>> = BTreeMap::new();
        for (i, e) in entries.iter().enumerate() {
            let parts: Vec<&str> = e.path.split('/').collect();
            for n in 1..parts.len() {
                want.entry(parts[..n].join("/")).or_insert(None);
            }
            want.insert(e.path.clone(), e.size);
            if let Some(size) = e.size {
                let (_, first) = found[&e.path];
                let sample = size.min(4096);
                let head = volume.file(first, size.min(4096));
                let expect: Vec<u8> = (0..sample).map(|k| content(i, k)).collect();
                prop_assert_eq!(&head[..usize::try_from(sample).unwrap()], &expect[..], "{}", e.path);
                if size > 0 {
                    let chain = volume.chain(first).len() as u64;
                    prop_assert_eq!(chain, size.div_ceil(volume_cluster(&img.writes)), "{}", e.path);
                }
            }
        }
        let got: BTreeMap<String, Option<u64>> = found.into_iter().map(|(p, (s, _))| (p, s)).collect();
        prop_assert_eq!(got, want);
    }
}

/// The cluster size the boot sector states.
fn volume_cluster(writes: &[(u64, twin_core::fat32::Piece)]) -> u64 {
    let d = super::fat32_read::Disk(writes);
    let bs = d.read(1 << 20, 512);
    u64::from(bs[13]) * u64::from(u16::from_le_bytes([bs[11], bs[12]]))
}
