//! The host's side of the agent's protocol (docs/CONTRACT.md T17, T18): one connection per use,
//! a request written, its answer read back by id.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::os::unix::net::UnixStream;
use std::time::Duration;
use twin_core::agent_wire::answer_failure;
use twin_core::code::{Code, Failure};
use twin_core::url::AgentUrl;

const CONNECT: Duration = Duration::from_secs(4);

fn unreachable(url: &AgentUrl, why: &str) -> Failure {
    Failure::new(
        Code::Unreachable,
        format!("the agent at {} does not answer: {why}", url.to_text()),
    )
}

/// Sends `request` (an object without an id) and returns the answer's fields.
///
/// # Errors
/// `unreachable` when the agent does not answer, or the failure the agent answered with.
pub fn call(url: &AgentUrl, mut request: Value) -> Result<Value, Failure> {
    if let Value::Object(m) = &mut request {
        m.insert("id".into(), json!(1));
    }
    let line = format!("{request}\n");
    let reply = match url {
        AgentUrl::Tcp { host, port, .. } => {
            let addr = (host.as_str(), *port)
                .to_socket_addrs()
                .map_err(|e| unreachable(url, &e.to_string()))?
                .next()
                .ok_or_else(|| unreachable(url, "no address"))?;
            let s = TcpStream::connect_timeout(&addr, CONNECT)
                .map_err(|e| unreachable(url, &e.to_string()))?;
            exchange(
                url,
                s.try_clone()
                    .map_err(|e| unreachable(url, &e.to_string()))?,
                s,
                &line,
            )?
        }
        AgentUrl::Unix { path } => {
            let s = UnixStream::connect(path).map_err(|e| unreachable(url, &e.to_string()))?;
            exchange(
                url,
                s.try_clone()
                    .map_err(|e| unreachable(url, &e.to_string()))?,
                s,
                &line,
            )?
        }
        AgentUrl::Vsock { .. } => {
            return Err(Failure::new(
                Code::Unsupported,
                "a vsock agent is reached through its twin's engine",
            ));
        }
    };
    match answer_failure(&reply) {
        Some(f) => Err(f),
        None => Ok(reply),
    }
}

fn exchange(
    url: &AgentUrl,
    mut w: impl Write,
    r: impl std::io::Read,
    line: &str,
) -> Result<Value, Failure> {
    w.write_all(line.as_bytes())
        .and_then(|()| w.flush())
        .map_err(|e| unreachable(url, &e.to_string()))?;
    let mut text = String::new();
    BufReader::new(r)
        .read_line(&mut text)
        .map_err(|e| unreachable(url, &e.to_string()))?;
    if text.is_empty() {
        return Err(unreachable(url, "it closed the connection"));
    }
    serde_json::from_str(&text).map_err(|e| {
        Failure::new(
            Code::Guest,
            format!("the agent answered something else: {e}"),
        )
    })
}
