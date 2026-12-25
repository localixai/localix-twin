//! Tests of finding a disk left attached: `hdiutil info` as macOS 26 writes it, and a real image.

use super::attached;
use std::path::Path;

const INFO: &str = "framework       : 671.100.2
================================================
image-path      : /tmp/other/disk.img
image-type      : read/write
/dev/disk6\tGUID_partition_scheme\t
/dev/disk7\tEF57347C-0000-11AA-AA11-00306543ECAC\t
================================================
image-path      : /tmp/x: y/disk.img
image-type      : read/write
/dev/disk10\tEF57347C-0000-11AA-AA11-00306543ECAC\t
/dev/disk10s1\t41504653-0000-11AA-AA11-00306543ECAC\t/private/tmp/x/mnt
/dev/disk9\tGUID_partition_scheme\t
/dev/disk9s1\t7C3457EF-0000-11AA-AA11-00306543ECAC\t
";

#[test]
fn the_disk_is_the_one_of_that_very_image() {
    let of = |image: &str| attached(INFO, |p| p == Path::new(image));
    assert_eq!(of("/tmp/other/disk.img"), Some("disk6"));
    assert_eq!(of("/tmp/x: y/disk.img"), Some("disk9"));
    assert_eq!(of("/tmp/other"), None);
}

#[cfg(target_os = "macos")]
#[test]
fn an_attached_image_is_let_go_and_a_free_one_is_left_alone() {
    use super::{let_go, same};
    use crate::vm_disk::run;
    let dir = std::env::temp_dir().join(format!("twin-disk-left-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let disk = dir.join("disk.img");
    std::fs::File::create(&disk)
        .and_then(|f| f.set_len(20 << 20))
        .unwrap();
    let_go(&disk).unwrap();
    run(
        "hdiutil",
        &[
            "attach".as_ref(),
            "-nomount".as_ref(),
            "-imagekey".as_ref(),
            "diskimage-class=CRawDiskImage".as_ref(),
            disk.as_os_str(),
        ],
    )
    .unwrap();
    let there = || {
        let info = run("hdiutil", &["info".as_ref()]).unwrap();
        attached(&info, |p| same(p, &disk)).is_some()
    };
    assert!(there());
    let_go(&disk).unwrap();
    assert!(!there());
    std::fs::remove_dir_all(dir).unwrap();
}
