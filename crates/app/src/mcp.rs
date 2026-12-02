//! `twin mcp` (docs/CONTRACT.md T22, T29, T32): MCP over stdin and stdout, newline-delimited
//! JSON-RPC 2.0. Requests are answered in order; notifications get no answer; stdout carries
//! only JSON-RPC messages. One `Twins` lives for the whole server, so each twin's screen session
//! stays open and its frame current between calls (T34).

use crate::mcp_tools::{call, tools};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use twin_adapters::twins::Twins;

/// The protocol version answered when the client names none.
const PROTOCOL: &str = "2025-06-18";

/// Serves until stdin ends.
pub(crate) fn serve(home: PathBuf) {
    let mut twins = Twins::new(home);
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = handle(&mut twins, &line) {
            let _ = writeln!(stdout, "{reply}").and_then(|()| stdout.flush());
        }
    }
}

fn error(id: &Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// The answer to one message, none for a notification.
fn handle(twins: &mut Twins, line: &str) -> Option<Value> {
    let Ok(msg) = serde_json::from_str::<Value>(line) else {
        return Some(error(&Value::Null, -32700, "parse error"));
    };
    let id = msg.get("id")?.clone();
    let method = msg
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "initialize" => json!({
            "protocolVersion": params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL),
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": { "name": "localix-twin", "version": env!("CARGO_PKG_VERSION") },
            "instructions": "Twins are machines you can see and drive: take twin_screenshot first, then click, type and key in its pixels; twin_wait until the screen settles; twin_exec runs programs inside.",
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => {
            let name = params
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            call(twins, name, &args)
        }
        _ => return Some(error(&id, -32601, &format!("method not found: {method}"))),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}
