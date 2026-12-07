//! The agent's token: read only as 64 hex digits, said and heard as one line.

use super::Token;

const HEX: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

#[test]
fn a_token_is_64_hex_digits_and_nothing_else() {
    assert!(Token::parse(HEX).is_ok());
    assert!(
        Token::parse(&format!(" {HEX}\n")).is_ok(),
        "a file's line ending"
    );
    for bad in [
        "",
        "abc",
        HEX.get(1..).unwrap(),
        &format!("{HEX}0"),
        &HEX.replace('a', "g"),
    ] {
        assert_eq!(
            Token::parse(bad).unwrap_err().code.as_str(),
            "usage",
            "{bad:?}"
        );
    }
}

#[test]
fn the_hello_is_read_back_and_compared_whole() {
    let t = Token::parse(HEX).unwrap();
    let line = t.hello();
    assert_eq!(line, format!("{{\"token\":\"{HEX}\"}}"));
    assert!(t.heard_in(&line));
    assert!(t.heard_in(&format!(" {line} ")));
    assert_eq!(Token::from_hello(&line), Some(t.clone()));
    let other = Token::parse(&HEX.replace('f', "e")).unwrap();
    assert!(!t.heard_in(&other.hello()));
    for not in [
        "",
        "ready",
        "{}",
        r#"{"token":"abc"}"#,
        r#"{"id":1,"op":"ping"}"#,
    ] {
        assert!(!t.heard_in(not), "{not:?}");
        assert_eq!(Token::from_hello(not), None, "{not:?}");
    }
}

#[test]
fn a_token_never_shows_in_debug_output() {
    let t = Token::parse(HEX).unwrap();
    assert!(!format!("{t:?}").contains("0123"));
}
