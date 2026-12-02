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
