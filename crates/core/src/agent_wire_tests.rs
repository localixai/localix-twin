//! Requests read; answers carry their id.

use super::{Op, Request, error_answer};
use crate::code::Failure;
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
fn ready_reads_its_time_to_wait() {
    let r = Request::parse(r#"{"id":2,"op":"ready","timeoutMs":900}"#).unwrap();
    assert_eq!(
        r.op,
        Op::Ready {
            timeout_ms: Some(900)
        }
    );
    let r = Request::parse(r#"{"id":3,"op":"ready"}"#).unwrap();
    assert_eq!(r.op, Op::Ready { timeout_ms: None });
}
