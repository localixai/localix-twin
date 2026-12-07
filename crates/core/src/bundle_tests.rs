//! vm.json, run.json and Tart's config.json.

use super::{Bundle, DisplaySize, Platform, RunRecord, Size};
use crate::code::Code;
use crate::record::Os;

const TART: &str = r#"{"arch":"arm64","cpuCount":4,"cpuCountMin":2,"diskFormat":"raw",
"display":{"height":768,"width":1024},"ecid":"SUQ=","hardwareModel":"SFc=","macAddress":"2e:f5:12:3a:bf:bb",
"memorySize":8589934592,"memorySizeMin":4294967296,"os":"darwin","version":1}"#;

#[test]
fn a_tart_vm_becomes_a_retina_bundle_keeping_its_machine_identifier() {
    let b = Bundle::from_tart(TART, "02:00:00:00:00:01".into()).unwrap();
    assert_eq!((b.cpus, b.memory_mib), (4, 8192));
    assert_eq!(
        (b.display.width, b.display.height, b.display.ppi),
        (2048, 1536, 144)
    );
    assert_eq!(
        b.platform,
        Platform::Mac {
            hardware_model: "SFc=".into(),
            machine_id: "SUQ=".into()
        }
    );
    assert_eq!(b.mac, "02:00:00:00:00:01");
}

#[test]
fn a_linux_tart_vm_is_a_generic_machine_at_its_pixels() {
    let linux = TART.replace("\"darwin\"", "\"linux\"");
    let b = Bundle::from_tart(&linux, "02:00:00:00:00:03".into()).unwrap();
    assert_eq!((b.platform.clone(), b.os()), (Platform::Linux, Os::Linux));
    assert_eq!((b.display.width, b.display.height), (1024, 768));
    assert!(!b.to_json().contains("hardwareModel"), "{}", b.to_json());
    assert_eq!(Bundle::from_json(&b.to_json()).unwrap(), b);
}

#[test]
fn another_tart_os_is_unsupported() {
    let other = TART.replace("\"darwin\"", "\"windows\"");
    let e = Bundle::from_tart(&other, String::new()).unwrap_err();
    assert_eq!(e.code.as_str(), "unsupported");
}

#[test]
fn a_platform_s_fields_belong_to_its_os_alone() {
    let mac = Bundle::from_tart(TART, "m".into()).unwrap().to_json();
    let half = mac.replace("\"machineId\": \"SUQ=\",", "");
    assert!(Bundle::from_json(&half).is_err(), "{half}");
    let linux_with_model = mac.replace("\"os\": \"macos\"", "\"os\": \"linux\"");
    assert!(Bundle::from_json(&linux_with_model).is_err());
    let linux = Bundle::for_linux("m".into(), 1, 512, None);
    assert_eq!(
        (linux.cpus, linux.memory_mib),
        (2, 2048),
        "raised to the least"
    );
    assert_eq!(linux.display, DisplaySize::LINUX);
}

#[test]
fn vm_json_round_trips_and_is_strict() {
    let b = Bundle::from_tart(TART, "02:00:00:00:00:01".into()).unwrap();
    assert_eq!(Bundle::from_json(&b.to_json()).unwrap(), b);
    let extra = b.to_json().replacen('{', "{\"colour\":\"red\",", 1);
    assert!(Bundle::from_json(&extra).is_err());
    let v2 = b.to_json().replace("\"version\": 1", "\"version\": 2");
    assert!(Bundle::from_json(&v2).is_err());
}

#[test]
fn a_clone_keeps_everything_but_its_mac() {
    let b = Bundle::from_tart(TART, "02:00:00:00:00:01".into()).unwrap();
    let c = b.with_mac("02:00:00:00:00:02".into());
    assert_eq!(c.platform, b.platform, "macOS in the guest is bound to it");
    assert_ne!(c.mac, b.mac);
    assert_eq!(c.with_mac(b.mac.clone()), b);
}

#[test]
fn run_json_round_trips() {
    let r = RunRecord {
        pid: 42,
        screen: "vnc://:pw@127.0.0.1:5901".into(),
        agent: "unix:/tmp/a.sock".into(),
        suspendable: true,
    };
    assert_eq!(RunRecord::from_json(&r.to_json()).unwrap(), r);
}

#[test]
fn an_install_takes_what_is_asked_raised_to_what_the_image_needs() {
    let b = Bundle::for_install(
        "hw".into(),
        "id".into(),
        "m".into(),
        (2, 2048, None),
        (4, 4 << 30),
    );
    assert_eq!((b.cpus, b.memory_mib), (4, 4096));
    let b = Bundle::for_install(
        "hw".into(),
        "id".into(),
        "m".into(),
        (8, 16384, None),
        (4, 4 << 30),
    );
    assert_eq!((b.cpus, b.memory_mib), (8, 16384));
    assert_eq!(Bundle::from_json(&b.to_json()), Ok(b));
}

#[test]
fn sized_keeps_what_it_does_not_name_and_refuses_too_small() {
    let b = Bundle::for_install(
        "hw".into(),
        "id".into(),
        "m".into(),
        (4, 8192, None),
        (2, 0),
    );
    let same = b.sized(Size::default()).unwrap();
    assert_eq!((same.cpus, same.memory_mib), (4, 8192));
    let less = b
        .sized(Size {
            cpus: None,
            memory_mib: Some(4096),
            display: None,
        })
        .unwrap();
    assert_eq!((less.cpus, less.memory_mib), (4, 4096));
    assert_eq!(less.platform, b.platform);
    let more = b
        .sized(Size {
            cpus: Some(6),
            memory_mib: None,
            display: None,
        })
        .unwrap();
    assert_eq!((more.cpus, more.memory_mib), (6, 8192));
    assert_eq!(
        b.sized(Size {
            cpus: Some(1),
            memory_mib: None,
            display: None,
        })
        .unwrap_err()
        .code,
        Code::Usage
    );
    assert_eq!(
        b.sized(Size {
            cpus: None,
            memory_mib: Some(1024),
            display: None,
        })
        .unwrap_err()
        .code,
        Code::Usage
    );
}

#[test]
fn an_install_has_a_laptop_display_unless_told() {
    let b = Bundle::for_install(
        "hw".into(),
        "id".into(),
        "m".into(),
        (4, 8192, None),
        (2, 0),
    );
    assert_eq!(b.display, DisplaySize::INSTALL);
    let small = DisplaySize::parse("1920x1200@144").unwrap();
    let b = Bundle::for_install(
        "h".into(),
        "i".into(),
        "m".into(),
        (4, 8192, Some(small)),
        (2, 0),
    );
    assert_eq!(
        (b.display.width, b.display.height, b.display.ppi),
        (1920, 1200, 144)
    );
}

#[test]
fn a_display_reads_width_height_and_ppi_at_254_by_default() {
    let d = DisplaySize::parse("3024x1964").unwrap();
    assert_eq!((d.width, d.height, d.ppi), (3024, 1964, 254));
    assert_eq!(DisplaySize::parse("2048x1280@220").unwrap().ppi, 220);
    for bad in [
        "", "3024", "3024x", "x1964", "0x10", "10x0", "10x10@0", "10x10@", "a×b", "10x10x10",
    ] {
        assert_eq!(
            DisplaySize::parse(bad).unwrap_err().code,
            Code::Usage,
            "{bad}"
        );
    }
}

#[test]
fn sized_changes_the_display_and_keeps_it_unasked() {
    let b = Bundle::for_install(
        "hw".into(),
        "id".into(),
        "m".into(),
        (4, 8192, None),
        (2, 0),
    );
    let d = DisplaySize::parse("1920x1200").unwrap();
    let to = Size {
        display: Some(d),
        ..Size::default()
    };
    assert_eq!(b.sized(to).unwrap().display, d);
    assert_eq!(b.sized(Size::default()).unwrap().display, b.display);
}

#[test]
fn a_windows_bundle_runs_on_qemu_and_carries_no_mac_identity() {
    let text = r#"{"version":1,"os":"windows","cpus":4,"memoryMib":6144,"display":{"width":2560,"height":1600,"ppi":192},"mac":"02:00:00:00:00:01"}"#;
    let b = Bundle::from_json(text).unwrap();
    assert_eq!(b.platform, Platform::Windows);
    assert_eq!(b.os(), Os::Windows);
    assert_eq!(b.platform.engine(), crate::record::EngineKind::Qemu);
    assert_eq!(Platform::Linux.engine(), crate::record::EngineKind::Vz);
    assert!(b.can_suspend());
    let back: serde_json::Value = serde_json::from_str(&b.to_json()).unwrap();
    assert_eq!(
        back,
        serde_json::from_str::<serde_json::Value>(text).unwrap()
    );
    assert!(Bundle::from_json(&text.replace("\"mac\"", "\"machineId\":\"SUQ=\",\"mac\"")).is_err());
}

#[test]
fn a_new_windows_machine_takes_the_contract_defaults() {
    let b = Bundle::for_windows("02:00:00:00:00:01".into(), Size::default()).unwrap();
    assert_eq!((b.cpus, b.memory_mib), (4, 6144));
    assert_eq!(
        (b.display.width, b.display.height, b.display.ppi),
        (2560, 1600, 192)
    );
}
