//! Permission answers: the OS's statuses, the wire both ways, the text.

use super::{Automation, Permissions};
use crate::code::Code;
use serde_json::json;
use std::collections::BTreeMap;

#[test]
fn the_os_statuses_read_as_their_meanings() {
    assert_eq!(Automation::from_status(0), Automation::Allowed);
    assert_eq!(Automation::from_status(-1743), Automation::Denied);
    assert_eq!(Automation::from_status(-1744), Automation::Ask);
    assert_eq!(Automation::from_status(-600), Automation::NotRunning);
    assert_eq!(Automation::from_status(-50), Automation::Failed(-50));
}

#[test]
fn an_answer_round_trips_through_its_json() {
    let p = Permissions {
        accessibility: true,
        screen_capture: false,
        automation: BTreeMap::from([
            ("com.apple.finder".to_owned(), Automation::Ask),
            ("com.apple.systemevents".to_owned(), Automation::Failed(-50)),
        ]),
        without_picker: None,
    };
    let v = p.to_json();
    assert_eq!(v["screenCapture"], json!(false));
    assert_eq!(v["automation"]["com.apple.finder"], json!("ask"));
    assert_eq!(Permissions::from_json(&v), Ok(p.clone()));
    assert!(p.lines().contains("automation of com.apple.finder: ask"));
    assert!(v.get("captureWithoutPicker").is_none());
}

#[test]
fn the_host_adds_whether_captures_go_without_the_picker() {
    let mut p = Permissions::from_json(&json!({
        "accessibility": true, "screenCapture": true, "automation": {}
    }))
    .unwrap();
    assert_eq!(p.without_picker, None, "the agent never says it");
    for (known, word) in [(true, "approved"), (false, "not approved")] {
        p.without_picker = Some(known);
        let v = p.to_json();
        assert_eq!(v["captureWithoutPicker"], json!(known));
        assert_eq!(Permissions::from_json(&v), Ok(p.clone()));
        assert!(
            p.lines()
                .contains(&format!("screen capture without the picker: {word}")),
            "{}",
            p.lines()
        );
    }
    assert!(p.lines().contains("twin down"), "it says how to approve it");
}

#[test]
fn an_answer_without_its_fields_is_guest() {
    for v in [
        json!({}),
        json!({ "accessibility": true, "screenCapture": true }),
        json!({ "accessibility": true, "screenCapture": true, "automation": { "x": "maybe" } }),
    ] {
        assert_eq!(Permissions::from_json(&v).unwrap_err().code, Code::Guest);
    }
}
