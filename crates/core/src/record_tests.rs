//! Records read strictly and written back the same.

use super::Record;

const DOC: &str = r#"{"version":1,"name":"demo","engine":"attach","os":"macos","screen":"vnc://:secret@127.0.0.1:5900","agent":"tcp://127.0.0.1:7000"}"#;

#[test]
fn the_documented_form_round_trips() {
    let r = Record::from_json(DOC, "demo").unwrap();
    let again: serde_json::Value = serde_json::from_str(&r.to_text()).unwrap();
    assert_eq!(
        again,
        serde_json::from_str::<serde_json::Value>(DOC).unwrap()
    );
    assert!(r.to_text().find("\"version\"") < r.to_text().find("\"name\""));
}

#[test]
fn unknown_fields_and_versions_are_errors() {
    let odd = DOC.replace("\"os\"", "\"colour\":\"red\",\"os\"");
    assert!(Record::from_json(&odd, "demo").is_err());
    assert!(Record::from_json(&DOC.replace("\"version\":1", "\"version\":2"), "demo").is_err());
    assert!(Record::from_json(DOC, "other").is_err());
}

#[test]
fn a_windows_twin_on_the_qemu_engine_round_trips() {
    let doc = DOC
        .replace("\"attach\"", "\"qemu\"")
        .replace("\"macos\"", "\"windows\"");
    let r = Record::from_json(&doc, "demo").unwrap();
    assert_eq!(
        (r.engine, r.os),
        (super::EngineKind::Qemu, super::Os::Windows)
    );
    assert!(r.to_text().contains("\"qemu\"") && r.to_text().contains("\"windows\""));
}
