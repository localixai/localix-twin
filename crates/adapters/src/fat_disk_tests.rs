//! The plan written into a sparse file puts every piece where the plan says.

use super::write;
use std::os::unix::fs::FileExt;
use twin_core::fat32::{Entry, Piece, layout};

#[test]
fn every_piece_lands_at_its_offset_and_the_disk_has_the_plans_size() {
    let dir = std::env::temp_dir().join(format!("twin-fat-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("b.txt");
    std::fs::write(&src, b"hello").unwrap();
    let entries = [
        Entry {
            path: "a".into(),
            size: None,
        },
        Entry {
            path: "a/b.txt".into(),
            size: Some(5),
        },
    ];
    let img = layout(&entries, "TWINSETUP").unwrap();
    let disk = dir.join("disk.img");
    write(&img, &[None, Some(src.clone())], &disk).unwrap();
    let f = std::fs::File::open(&disk).unwrap();
    assert_eq!(f.metadata().unwrap().len(), img.size);
    for (offset, piece) in &img.writes {
        let want = match piece {
            Piece::Bytes(b) => b.clone(),
            Piece::File { .. } => b"hello".to_vec(),
        };
        let mut got = vec![0; want.len()];
        f.read_exact_at(&mut got, *offset).unwrap();
        assert_eq!(got, want, "at {offset}");
    }
    std::fs::write(&src, b"changed size").unwrap();
    assert!(write(&img, &[None, Some(src)], &dir.join("again.img")).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}
