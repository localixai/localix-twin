//! Tests of finding the attached image's own disk in hdiutil's answer, and of writing onto a volume
//! whose links lead out of it.

use super::{whole_disk, write_inside};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

const FILE: &str = "Users/twin/approvals.plist";

/// A folder as a mounted volume `disk`, beside a file of this Mac, `mine`.
fn volume(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("twin-disk-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("disk")).unwrap();
    fs::create_dir(dir.join("home")).unwrap();
    fs::write(dir.join("home/mine"), "mine").unwrap();
    dir
}

#[test]
fn a_file_on_the_disk_is_made_with_its_folders_and_rewritten_in_place() {
    use std::os::unix::fs::MetadataExt;
    let dir = volume("plain");
    // The home itself may be behind a link: that one is the person's.
    symlink(dir.join("disk"), dir.join("root")).unwrap();
    let file = dir.join("disk").join(FILE);
    write_inside(&dir.join("root"), FILE, b"a long first text").unwrap();
    let made = fs::metadata(&file).unwrap().ino();
    write_inside(&dir.join("root"), FILE, b"second").unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "second");
    assert_eq!(fs::metadata(&file).unwrap().ino(), made, "the same file");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn no_link_on_the_disk_leads_a_write_out_of_it() {
    let dir = volume("links");
    let twin = dir.join("disk/Users/twin");
    let refused = |what: &str| {
        write_inside(&dir.join("disk"), FILE, b"approval").expect_err(what);
        let mine = fs::read_to_string(dir.join("home/mine")).unwrap();
        assert_eq!(mine, "mine", "{what}");
        assert_eq!(fs::read_dir(dir.join("home")).unwrap().count(), 1, "{what}");
    };
    fs::create_dir_all(&twin).unwrap();
    symlink("../../../home/mine", twin.join("approvals.plist")).unwrap();
    refused("the file is a link to a file");
    fs::remove_file(twin.join("approvals.plist")).unwrap();
    symlink(dir.join("home/new"), twin.join("approvals.plist")).unwrap();
    refused("the file is a link to a place without one");
    fs::remove_dir_all(&twin).unwrap();
    symlink(dir.join("home"), &twin).unwrap();
    refused("a folder on the way is a link");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_pipe_in_the_files_place_is_refused_and_not_waited_on() {
    let dir = volume("pipe");
    fs::create_dir_all(dir.join("disk/Users/twin")).unwrap();
    let mode = nix::sys::stat::Mode::from_bits_truncate(0o600);
    nix::unistd::mkfifo(&dir.join("disk").join(FILE), mode).unwrap();
    write_inside(&dir.join("disk"), FILE, b"approval").unwrap_err();
    fs::remove_dir_all(dir).unwrap();
}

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
