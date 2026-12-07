//! The host's side of a `qemu` twin's agent (docs/CONTRACT.md T64): the agent listens in the guest
//! and QEMU forwards a port of this Mac's loopback to it; the host's first line on every connection
//! is the image's token, `{"token":"<hex>"}`, then the protocol of §4, one request and its answer.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;
use twin_core::agent_wire::answer_failure;
use twin_core::code::{Code, Failure};

const CONNECT: Duration = Duration::from_secs(4);

/// Sends `request` (an object without an id) to the agent behind `port` with `token`, and waits
/// up to `within` for its answer.
///
/// # Errors
/// `unreachable` when nothing answers, or the agent's failure.
pub fn call(port: u16, token: &str, request: Value, within: Duration) -> Result<Value, Failure> {
    let v = ask(port, token, request, within)?;
    match answer_failure(&v) {
        Some(f) => Err(f),
        None => Ok(v),
    }
}

/// As [`call`], the answer kept as the agent wrote it, a failure among them.
///
/// # Errors
/// `unreachable` when nothing answers.
pub fn ask(port: u16, token: &str, mut request: Value, within: Duration) -> Result<Value, Failure> {
    let unreachable = |why: String| {
        Failure::new(
            Code::Unreachable,
            format!("the agent at 127.0.0.1:{port} does not answer: {why}"),
        )
    };
    if let Value::Object(m) = &mut request {
        m.insert("id".into(), json!(1));
    }
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut s =
        TcpStream::connect_timeout(&addr, CONNECT).map_err(|e| unreachable(e.to_string()))?;
    s.set_read_timeout(Some(within.max(Duration::from_millis(1))))
        .map_err(|e| unreachable(e.to_string()))?;
    let hello = json!({ "token": token });
    s.write_all(format!("{hello}\n{request}\n").as_bytes())
        .map_err(|e| unreachable(e.to_string()))?;
    let mut line = String::new();
    BufReader::new(s)
        .read_line(&mut line)
        .map_err(|e| unreachable(e.to_string()))?;
    if line.trim().is_empty() {
        return Err(unreachable("the connection closed unanswered".into()));
    }
    serde_json::from_str(line.trim()).map_err(|e| unreachable(e.to_string()))
}
