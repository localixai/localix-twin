//! Tests of finding the attached image's own disk in hdiutil's answer.

use super::whole_disk;

#[test]
fn the_disk_is_the_one_with_the_partition_scheme_wherever_it_is_listed() {
    let out = "/dev/disk10         \tEF57347C-0000-11AA-AA11-0030654\t\n\
               /dev/disk10s1       \t41504653-0000-11AA-AA11-0030654\t\n\
               /dev/disk8          \tGUID_partition_scheme          \t\n\
               /dev/disk8s2        \tApple_APFS                     \t\n\
               /dev/disk9          \tEF57347C-0000-11AA-AA11-0030654\t\n";
    assert_eq!(whole_disk(out), Some("disk8"));
}

#[test]
fn without_a_partition_scheme_the_first_whole_disk_is_taken() {
    let out = "/dev/disk4s1\tApple_APFS\t\n/dev/disk4\tFDisk_partition_scheme\t\n";
    assert_eq!(whole_disk(out), Some("disk4"));
    assert_eq!(whole_disk("nothing attached\n"), None);
}
