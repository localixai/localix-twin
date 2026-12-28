//! Tests of what `twin doctor` answers.

use super::{Fix, Problem, is_older, lines, to_json};
use crate::record::Os;

#[test]
fn an_older_twin_is_told_by_its_numbers_or_by_saying_nothing() {
    assert!(is_older(None, "0.3.0"));
    assert!(is_older(Some("0.3.0"), "0.4.0"));
    assert!(is_older(Some("0.9.0"), "0.10.0"));
    assert!(!is_older(Some("0.4.0"), "0.4.0"));
    assert!(!is_older(Some("0.4.1-next.2"), "0.4.0"));
}

#[test]
fn a_problem_is_said_to_programs_and_to_people() {
    assert_eq!(to_json(&[]).to_string(), r#"{"problems":[]}"#);
    assert_eq!(lines(&[]), "nothing is wrong");
    let old = Problem {
        id: "older:box".into(),
        twin: Some("box".into()),
        os: Some(Os::Linux),
        said: "box is run by an older twin".into(),
        fix: Some(Fix::Restart),
    };
    let lost = Problem {
        id: "unready:android".into(),
        twin: None,
        os: Some(Os::Android),
        said: "Android is not whole".into(),
        fix: None,
    };
    let v = to_json(&[old.clone(), lost.clone()]);
    let expected = serde_json::json!({ "problems": [
        { "id": "older:box", "twin": "box", "os": "linux",
          "said": "box is run by an older twin", "fix": "restart" },
        { "id": "unready:android", "twin": null, "os": "android",
          "said": "Android is not whole", "fix": null },
    ] });
    assert_eq!(v, expected);
    let text = lines(&[old, lost]);
    assert!(text.contains("twin doctor --fix older:box"), "{text}");
    assert!(text.ends_with("Android is not whole"));
}
