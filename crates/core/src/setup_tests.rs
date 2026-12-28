//! Tests of the state `twin setup` says: the contract's own line, and what is still to come.

use super::{Act, License, Load, Setup, State, Step, line};
use crate::record::Os;
use serde_json::json;

const TERMS: &[License] = &[License {
    name: "Terms",
    url: "https://example.org/terms",
}];

fn sized(received: u64, size: u64) -> Load {
    Load::Bytes { received, size }
}

fn setup() -> Setup {
    let mut tools = Step::new(
        "tools",
        "Android tools",
        false,
        sized(1_200_000, 436_000_000),
    );
    tools.state = State::Running;
    Setup {
        os: Os::Android,
        licenses: TERMS,
        steps: vec![
            tools,
            Step::new("system", "Android 16", false, sized(0, 1_958_000_000)),
            Step::new("phone", "The phone", false, Load::None),
        ],
    }
}

#[test]
fn the_state_is_one_object_with_every_step() {
    let expected = json!({ "setup": {
        "os": "android", "ready": false, "download": 2_392_800_000u64,
        "licenses": [{ "name": "Terms", "url": "https://example.org/terms" }],
        "steps": [
            { "id": "tools", "name": "Android tools", "state": "running", "received": 1_200_000,
              "size": 436_000_000, "said": null },
            { "id": "system", "name": "Android 16", "state": "waiting", "received": null,
              "size": 1_958_000_000u64, "said": null },
            { "id": "phone", "name": "The phone", "state": "waiting", "received": null,
              "size": null, "said": null },
        ],
    } });
    assert_eq!(setup().to_json(), expected);
}

#[test]
fn what_is_done_is_no_download_and_once_all_is_no_terms_are_asked() {
    let mut s = setup();
    s.step("tools").unwrap().state = State::Done;
    assert_eq!(s.download(), Some(1_958_000_000));
    for step in &mut s.steps {
        step.state = State::Done;
    }
    assert!(s.ready());
    assert_eq!(s.download(), Some(0));
    assert_eq!(s.to_json()["setup"]["licenses"], json!([]));
}

#[test]
fn a_size_not_known_makes_the_whole_unknown_until_its_step_is_done() {
    let mut s = setup();
    s.step("system").unwrap().load = Load::Unsized;
    assert_eq!(s.download(), None);
    assert_eq!(s.to_json()["setup"]["download"], json!(null));
    s.step("system").unwrap().state = State::Done;
    assert_eq!(s.download(), Some(434_800_000));
}

#[test]
fn a_persons_step_says_what_brings_them_there() {
    let mut step = Step::new("xcode", "Xcode", false, Load::Unsized);
    step.state = State::Person;
    step.act = Some(Act::Open {
        label: "Open the App Store",
        url: "macappstore://x",
    });
    let v = step.to_json();
    assert_eq!(
        v["act"],
        json!({ "label": "Open the App Store", "url": "macappstore://x" })
    );
    assert_eq!(line(&step), "Xcode: person (macappstore://x)");
    step.act = Some(Act::Admin { label: "Allow…" });
    assert_eq!(
        step.to_json()["act"],
        json!({ "label": "Allow…", "run": "admin" })
    );
}

#[test]
fn a_step_for_a_person_has_its_bytes_and_its_words() {
    let mut s = setup();
    let tools = s.step("tools").unwrap();
    tools.said = Some("downloading".into());
    assert_eq!(
        line(tools),
        "Android tools: running, 1 MB of 436 MB, downloading"
    );
    assert!(s.lines().contains("Android 16: waiting, 1.9 GB"));
    assert!(
        s.lines()
            .ends_with("terms: Terms (https://example.org/terms)")
    );
}
