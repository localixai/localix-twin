//! Tests of the script `twin open` hands to the system: an address stays one AppleScript string,
//! whatever its password holds.

use super::script;
use twin_core::url::ScreenUrl;

#[test]
fn the_script_opens_the_address() {
    let screen = ScreenUrl::parse("vnc://:k2z7@127.0.0.1:54779").unwrap();
    assert_eq!(
        script(&screen),
        "open location \"vnc://:k2z7@127.0.0.1:54779\"\n"
    );
}

#[test]
fn a_password_cannot_end_the_string() {
    let screen = ScreenUrl::parse(r#"vnc://:a"b\c@127.0.0.1:5900"#).unwrap();
    assert_eq!(
        script(&screen),
        "open location \"vnc://:a\\\"b\\\\c@127.0.0.1:5900\"\n"
    );
}
