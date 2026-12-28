//! Tests of the pinned Android packages and the phone made from them.

use super::{EMULATOR, PHONE_ROOM, PLATFORM_TOOLS, SYSTEM, phone_config, phone_ini};

#[test]
fn the_room_kept_for_the_phone_is_what_the_emulator_wants_for_its_disk() {
    let config = phone_config();
    let disk = config.lines().find_map(|l| {
        l.strip_prefix("disk.dataPartition.size=")?
            .strip_suffix('G')
    });
    let gib: u64 = disk.unwrap().parse().unwrap();
    assert!(PHONE_ROOM * 10 >= gib * 1024 * 1024 * 1024 * 12 - 60);
}

#[test]
fn every_package_is_pinned_to_one_file_of_googles() {
    for p in [PLATFORM_TOOLS, EMULATOR, SYSTEM] {
        assert!(
            p.url.starts_with("https://dl.google.com/android/"),
            "{}",
            p.url
        );
        assert_eq!(p.sha256.len(), 64);
        assert!(p.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
        assert!(p.unpacked > p.size);
        assert!(p.at.ends_with(p.inside));
    }
}

#[test]
fn the_phone_names_the_image_inside_the_sdk_and_leaves_its_graphics_open() {
    let config = phone_config();
    let sysdir = format!("image.sysdir.1={}/\n", SYSTEM.at);
    assert!(config.contains(&sysdir), "{config}");
    assert!(config.contains("hw.gpu.mode=auto\n"));
    assert!(config.lines().all(|l| l.split_once('=').is_some()));
    assert!(phone_ini("/a b/phone.avd").contains("path=/a b/phone.avd\n"));
}
