//! Profiles read strictly.

use super::{Profile, Wallpaper, rgb};

#[test]
fn the_documented_profile_reads() {
    let p = Profile::from_json(r##"{"appearance":"dark","accent":"blue","wallpaper":{"color":"#1E1E2E"},"dock":{"autohide":true,"size":48},"desktopIcons":false,"menuBarClock":false,"resolution":{"width":1920,"height":1080},"packages":["jq"],"files":[],"run":[["true"]]}"##).unwrap();
    assert_eq!(p.wallpaper, Some(Wallpaper::Color("#1e1e2e".into())));
    assert_eq!(rgb("#1e1e2e"), [0x1e, 0x1e, 0x2e]);
}

#[test]
fn wrong_fields_are_usage_naming_them() {
    let e = Profile::from_json(r#"{"apperance":"dark"}"#).unwrap_err();
    assert!(e.message.contains("apperance"), "{e}");
    for bad in [
        r#"{"appearance":"blue"}"#,
        r##"{"wallpaper":{"color":"#12345"}}"##,
        r#"{"wallpaper":{"color":"navy"}}"#,
        r#"{"packages":["-rf"]}"#,
        r#"{"run":[[]]}"#,
    ] {
        assert!(Profile::from_json(bad).is_err(), "{bad}");
    }
}

#[test]
fn services_are_the_lean_groups_and_lean_sh_knows_each() {
    let lean = include_str!("../../../images/macos/lean.sh");
    for name in super::SERVICES {
        assert!(
            lean.contains(&format!("    {name})")),
            "lean.sh has no group {name}"
        );
    }
    let e = Profile::from_json(r#"{"services":["spotlight","bluetooth"]}"#).unwrap_err();
    assert!(
        e.message.contains("bluetooth") && e.message.contains("spotlight"),
        "{e}"
    );
}
