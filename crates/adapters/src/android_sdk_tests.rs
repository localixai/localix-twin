//! Tests of the device listing and cloning, on a made-up AVD folder.

use super::{DEVICE, clone_avd, ini};
use std::fs;

#[test]
fn ini_values_read_by_key() {
    let t = "avd.ini.encoding=UTF-8\npath = /x/y.avd\ntarget=android-37.0\n";
    assert_eq!(ini(t, "path"), Some("/x/y.avd"));
    assert_eq!(ini(t, "target"), Some("android-37.0"));
    assert_eq!(ini(t, "nope"), None);
}

#[test]
fn a_device_clones_into_the_twin_without_its_locks() {
    let root = std::env::temp_dir().join(format!("twin-avd-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let home = root.join("avd");
    let src = home.join("phone.avd");
    fs::create_dir_all(src.join("snapshots")).unwrap();
    fs::write(src.join("config.ini"), "hw.lcd.width=1080\n").unwrap();
    fs::write(src.join("multiinstance.lock"), "").unwrap();
    fs::write(
        home.join("phone.ini"),
        format!("path={}\ntarget=android-37.0\n", src.display()),
    )
    .unwrap();
    let vm = root.join("twin/vm");
    clone_avd(&home, "phone", &vm).unwrap();
    let dst = vm.join(format!("{DEVICE}.avd"));
    assert!(dst.join("config.ini").is_file());
    assert!(dst.join("snapshots").is_dir());
    assert!(!dst.join("multiinstance.lock").exists());
    let ini_text = fs::read_to_string(vm.join(format!("{DEVICE}.ini"))).unwrap();
    assert!(
        ini_text.contains(&format!("path={}", dst.display())),
        "{ini_text}"
    );
    assert!(ini_text.contains("target=android-37.0"));
    assert_eq!(
        clone_avd(&home, "phone", &vm).unwrap_err().code,
        twin_core::code::Code::Exists
    );
    assert_eq!(
        clone_avd(&home, "tablet", &root.join("other"))
            .unwrap_err()
            .code,
        twin_core::code::Code::NotFound
    );
    fs::remove_dir_all(&root).unwrap();
}
