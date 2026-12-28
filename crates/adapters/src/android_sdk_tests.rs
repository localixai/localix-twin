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

#[test]
fn a_devices_panel_is_read_from_its_settings() {
    use super::panel;
    let p = panel("hw.lcd.density=420\nhw.lcd.height = 2400\nhw.lcd.width=1080\n");
    assert!(!p.wide);
    assert!((p.scale - 2.625).abs() < 1e-9);
    assert!(panel("hw.lcd.height=1600\nhw.lcd.width=2560").wide);
    assert!((panel("").scale - 1.0).abs() < 1e-9);
}

#[test]
fn a_device_draws_with_the_macs_graphics_unless_it_or_its_saved_state_says_otherwise() {
    use super::graphics;
    let auto = "hw.gpu.enabled=no\nhw.gpu.mode=auto";
    let own = |ini, saved| graphics(ini, saved).starts_with(&["-gpu", "host"]);
    assert!(own(auto, None));
    assert!(own("", None));
    assert!(own(auto, Some("hw.gpu.mode = host")));
    assert!(!own(auto, Some("hw.gpu.mode = lavapipe")));
    // Whoever set the device chose, its Vulkan with it.
    assert!(!own("hw.gpu.mode=swiftshader", None));
    assert!(!own("hw.gpu.mode=host", None));
}

#[test]
fn a_device_runs_on_the_sdk_that_holds_its_system() {
    use super::{is_whole, runs, sdk_of, system_of};
    let home = std::env::temp_dir().join(format!("twin-sdk-of-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    let vm = home.join("twins/droid/vm");
    let avd = vm.join(format!("{DEVICE}.avd"));
    fs::create_dir_all(&avd).unwrap();
    fs::write(
        avd.join("config.ini"),
        "image.sysdir.1=system-images/ours/\n",
    )
    .unwrap();
    assert_eq!(system_of(&avd).as_deref(), Some("system-images/ours"));
    let sdk = super::own(&home);
    assert!(!is_whole(&sdk, &avd));
    for file in [
        "emulator/emulator",
        "platform-tools/adb",
        "system-images/ours/system.img",
    ] {
        fs::create_dir_all(sdk.join(file).parent().unwrap()).unwrap();
        fs::write(sdk.join(file), "").unwrap();
    }
    assert!(runs(&sdk, &avd) && is_whole(&sdk, &avd));
    // Whatever SDK this Mac has besides, only this one holds that system.
    assert_eq!(sdk_of(&vm).unwrap(), sdk);
    fs::remove_dir_all(&home).unwrap();
}
