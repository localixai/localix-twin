//! Requests read; answers carry their id.

use super::{Op, Request, answer_failure, error_answer};
use crate::code::{Code, Failure};
use serde_json::json;

#[test]
fn requests_read() {
    let r =
        Request::parse(r#"{"id":"a","op":"exec","argv":["/bin/echo","x"],"timeoutMs":5}"#).unwrap();
    assert_eq!(r.id, json!("a"));
    assert!(matches!(
        r.op,
        Op::Exec {
            timeout_ms: Some(5),
            ..
        }
    ));
    let (id, e) = Request::parse(r#"{"id":10,"op":"teleport"}"#).unwrap_err();
    assert_eq!(id, json!(10));
    assert_eq!(e.code.as_str(), "usage");
}

#[test]
fn errors_answer_under_the_id() {
    let v = error_answer(&json!(7), &Failure::usage("x"));
    assert_eq!(
        v,
        json!({"id": 7, "error": {"code": "usage", "message": "x"}})
    );
}

#[test]
fn the_codes_an_agent_answers_come_back_as_they_were_sent() {
    for code in [
        Code::Timeout,
        Code::Usage,
        Code::Exists,
        Code::Unsupported,
        Code::Guest,
    ] {
        let sent = error_answer(&json!(7), &Failure::new(code, "m"));
        assert_eq!(answer_failure(&sent).map(|f| f.code), Some(code));
    }
    let other = json!({ "id": 7, "error": { "code": "engine", "message": "m" } });
    assert_eq!(answer_failure(&other).map(|f| f.code), Some(Code::Guest));
    assert_eq!(answer_failure(&json!({ "id": 7, "ok": true })), None);
}
