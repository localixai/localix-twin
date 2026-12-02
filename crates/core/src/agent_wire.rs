//! The agent's protocol (docs/CONTRACT.md T24-T26): newline-delimited JSON requests and answers,
//! matched by id. This module reads requests and shapes answers; running them is the adapters'.

use crate::code::{Code, Failure};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// Output kept per stream; more is cut and the answer says `truncated`.
pub const MAX_OUTPUT: usize = 16 * 1024 * 1024;

/// What a request asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    /// Runs a program.
    Exec {
        /// The program and its arguments.
        argv: Vec<String>,
        /// The working directory.
        cwd: Option<String>,
        /// Variables added to its environment.
        env: BTreeMap<String, String>,
        /// Its standard input.
        stdin: Option<String>,
        /// Milliseconds before it is killed.
        timeout_ms: Option<u64>,
    },
    /// Writes a file.
    Put {
        /// The path.
        path: String,
        /// The bytes, base64.
        data: String,
    },
    /// Reads a file.
    Get {
        /// The path.
        path: String,
    },
    /// Runs a command in the guest's shell, its output streamed (T38); the connection is its.
    Sh {
        /// The command line.
        command: String,
        /// The working directory; the agent's home when none.
        cwd: Option<String>,
        /// Variables added to its environment.
        env: BTreeMap<String, String>,
        /// Whether it runs as root.
        sudo: bool,
        /// Milliseconds before it is killed.
        timeout_ms: Option<u64>,
    },
    /// Says what the agent runs on.
    Ping,
    /// Says what the agent may do on its own screen (T41), asking no one.
    Permissions,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Wire {
    op: String,
    argv: Option<Vec<String>>,
    cwd: Option<String>,
    env: Option<BTreeMap<String, String>>,
    stdin: Option<String>,
    timeout_ms: Option<u64>,
    path: Option<String>,
    data: Option<String>,
    command: Option<String>,
    sudo: Option<bool>,
}

/// One request: its id (any JSON value, echoed) and what it asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// The id the answer carries.
    pub id: Value,
    /// The operation.
    pub op: Op,
}

impl Request {
    /// Reads one line; a request that cannot be read still yields its id when it has one.
    ///
    /// # Errors
    /// The id (or null) and a `usage` failure.
    pub fn parse(line: &str) -> Result<Self, (Value, Failure)> {
        let value: Value = serde_json::from_str(line)
            .map_err(|e| (Value::Null, Failure::usage(format!("not JSON: {e}"))))?;
        let id = value.get("id").cloned().unwrap_or(Value::Null);
        let w: Wire = serde_json::from_value(value)
            .map_err(|e| (id.clone(), Failure::usage(e.to_string())))?;
        let need = |v: Option<String>, what: &str| {
            v.ok_or_else(|| (id.clone(), Failure::usage(format!("{} needs {what}", w.op))))
        };
        let op = match w.op.as_str() {
            "exec" => match w.argv {
                Some(argv) if !argv.is_empty() => Op::Exec {
                    argv,
                    cwd: w.cwd,
                    env: w.env.unwrap_or_default(),
                    stdin: w.stdin,
                    timeout_ms: w.timeout_ms,
                },
                _ => return Err((id, Failure::usage("exec needs a non-empty argv"))),
            },
            "put" => Op::Put {
                path: need(w.path.clone(), "path")?,
                data: need(w.data, "data")?,
            },
            "get" => Op::Get {
                path: need(w.path, "path")?,
            },
            "sh" => Op::Sh {
                command: need(w.command, "command")?,
                cwd: w.cwd,
                env: w.env.unwrap_or_default(),
                sudo: w.sudo.unwrap_or(false),
                timeout_ms: w.timeout_ms,
            },
            "ping" => Op::Ping,
            "permissions" => Op::Permissions,
            other => return Err((id, Failure::usage(format!("unknown op {other:?}")))),
        };
        Ok(Self { id, op })
    }
}

/// A program's result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecResult {
    /// Its exit code (-1 when a signal ended it).
    pub exit: i32,
    /// Its standard output, as text.
    pub stdout: String,
    /// Its standard error, as text.
    pub stderr: String,
    /// How long it ran.
    pub ms: u64,
    /// Whether output was cut at `MAX_OUTPUT`.
    pub truncated: bool,
}

/// `{id, ...fields}`.
#[must_use]
pub fn answer(id: &Value, fields: Value) -> Value {
    let mut map = Map::new();
    map.insert("id".into(), id.clone());
    if let Value::Object(more) = fields {
        map.extend(more);
    }
    Value::Object(map)
}

/// The answer to an exec.
#[must_use]
pub fn exec_answer(id: &Value, r: &ExecResult) -> Value {
    let mut fields = json!({ "exit": r.exit, "stdout": r.stdout, "stderr": r.stderr, "ms": r.ms });
    if r.truncated
        && let Value::Object(m) = &mut fields
    {
        m.insert("truncated".into(), Value::Bool(true));
    }
    answer(id, fields)
}

/// A failure's answer.
#[must_use]
pub fn error_answer(id: &Value, f: &Failure) -> Value {
    answer(
        id,
        json!({ "error": { "code": f.code.as_str(), "message": f.message } }),
    )
}

/// Reads an answer's error back into a failure, when it carries one.
#[must_use]
pub fn answer_failure(v: &Value) -> Option<Failure> {
    let e = v.get("error")?;
    let code = match e.get("code").and_then(Value::as_str) {
        Some("timeout") => Code::Timeout,
        Some("usage") => Code::Usage,
        _ => Code::Guest,
    };
    let message = e
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("the agent failed");
    Some(Failure::new(code, message))
}

#[cfg(test)]
#[path = "agent_wire_tests.rs"]
mod tests;
