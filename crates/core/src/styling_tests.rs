//! Plans are deterministic and ordered.

use super::plan;
use crate::plan::to_json;
use crate::profile::Profile;
use crate::record::Os;

#[test]
fn the_same_profile_gives_the_same_plan() {
    let p =
        Profile::from_json(r#"{"run":[["true"]],"appearance":"dark","packages":["jq"]}"#).unwrap();
    let a = to_json(Os::Macos, &plan(Os::Macos, &p).unwrap()).to_string();
    let ids: Vec<String> = plan(Os::Macos, &p)
        .unwrap()
        .into_iter()
        .map(|s| s.id)
        .collect();
    assert_eq!(ids, ["packages", "appearance", "run-1"]);
    assert_eq!(
        a,
        to_json(Os::Macos, &plan(Os::Macos, &p).unwrap()).to_string()
    );
}

#[test]
fn linux_refuses_the_dock_naming_it() {
    let p = Profile::from_json(r#"{"dock":{"autohide":true}}"#).unwrap();
    assert!(plan(Os::Linux, &p).unwrap_err().message.contains("dock"));
}

#[test]
fn services_go_back_on_through_the_guests_lean_step_before_run() {
    let p = Profile::from_json(r#"{"run":[["true"]],"services":["spotlight","siri"]}"#).unwrap();
    let steps = to_json(Os::Macos, &plan(Os::Macos, &p).unwrap());
    assert_eq!(steps["steps"][0]["id"], "services");
    assert_eq!(
        steps["steps"][0]["argv"],
        serde_json::json!([
            "/usr/local/share/localix-twin/lean.sh",
            "on",
            "spotlight",
            "siri"
        ])
    );
    assert_eq!(steps["steps"][1]["id"], "run-1");
    assert!(
        plan(Os::Linux, &p)
            .unwrap_err()
            .message
            .contains("services")
    );
}

#[test]
fn linux_styles_xfce_with_argv_only() {
    let p = Profile::from_json(
        r##"{"packages":["jq"],"appearance":"dark","wallpaper":{"color":"#101010"},"desktopIcons":false,"resolution":{"width":1920,"height":1080}}"##,
    )
    .unwrap();
    let steps = to_json(Os::Linux, &plan(Os::Linux, &p).unwrap());
    let ids: Vec<&str> = steps["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "packages-update",
            "packages",
            "appearance",
            "wallpaper-image",
            "wallpaper-set-0",
            "wallpaper-set-1",
            "wallpaper-set-2",
            "wallpaper-set-3",
            "desktop",
            "resolution"
        ]
    );
    assert_eq!(steps["steps"][1]["argv"][0], "sudo");
    assert_eq!(steps["steps"][2]["argv"][9], "Adwaita-dark");
    assert_eq!(
        steps["steps"][4]["argv"][5],
        "/backdrop/screen0/monitorVirtual-1/workspace0/last-image"
    );
    assert_eq!(
        steps["steps"][9]["argv"]
            .as_array()
            .unwrap()
            .last()
            .unwrap(),
        "1920x1080"
    );
}

#[test]
fn windows_styles_with_argv_and_refuses_the_dock() {
    let p = Profile::from_json(
        r##"{"appearance":"dark","wallpaper":{"color":"#101010"},"resolution":{"width":1280,"height":800},"packages":["Git.Git"]}"##,
    )
    .unwrap();
    let steps = to_json(Os::Windows, &plan(Os::Windows, &p).unwrap());
    assert_eq!(steps["os"], "windows");
    let ids: Vec<&str> = steps["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "packages-1",
            "appearance-apps",
            "appearance-system",
            "wallpaper-image",
            "wallpaper-set",
            "wallpaper-refresh",
            "resolution"
        ]
    );
    assert_eq!(steps["steps"][0]["argv"][0], "winget");
    assert_eq!(steps["steps"][6]["argv"][4], "1280x800");
    let dock = Profile::from_json(r#"{"dock":{"autohide":true}}"#).unwrap();
    assert!(
        plan(Os::Windows, &dock)
            .unwrap_err()
            .message
            .contains("dock")
    );
}
