//! The agent's protocol (docs/CONTRACT.md T24-T26): newline-delimited JSON requests and answers,
//! matched by id. This module reads requests and shapes answers; running them is the adapters'.

use crate::code::{Code, Failure};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// What the guest's agent can do, counted up whenever an op is added or changes how it answers:
/// 1 the first agent (no number), 2 with recording, 3 no longer held by a program left in the
/// background (`exec` and `sh`; the messages are those of 2). A host whose number is higher
/// replaces an older agent.
pub const PROTOCOL: u64 = 3;

/// Output kept per stream; more is cut and the answer says `truncated`.
pub const MAX_OUTPUT: usize = 16 * 1024 * 1024;

/// The longest line an agent can honestly answer with, a file's bytes (`get`) aside: both outputs
/// whole, each byte as JSON's six-character escape, and room for the rest. A host reads no further.
pub const MAX_ANSWER: usize = 2 * 6 * MAX_OUTPUT + 1024 * 1024;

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
    /// Records the main display, streamed on this connection (T50); the connection is its.
    Record(Recording),
    /// Ends the recording in progress (T50).
    RecordStop,
}

/// How a recording is asked for (T49, T50): already checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recording {
    /// Frames a second at most, 1 to 120.
    pub fps: u32,
    /// Whether the cursor is drawn.
    pub cursor: bool,
    /// HEVC instead of H.264.
    pub hevc: bool,
    /// Whether a ring is drawn where a button goes down.
    pub clicks: bool,
}

impl Recording {
    /// The fewest and most frames a second.
    pub const FPS: std::ops::RangeInclusive<u32> = 1..=120;

    /// Checks a recording's options; what is missing takes its default (60, the cursor, H.264, no
    /// rings).
    ///
    /// # Errors
    /// `usage` for a rate out of range or a codec other than `h264` and `hevc`.
    pub fn new(
        fps: Option<u64>,
        cursor: Option<bool>,
        codec: Option<&str>,
        clicks: Option<bool>,
    ) -> Result<Self, Failure> {
        let fps = u32::try_from(fps.unwrap_or(60))
            .ok()
            .filter(|f| Self::FPS.contains(f))
            .ok_or_else(|| Failure::usage("fps is 1 to 120"))?;
        let hevc = match codec.unwrap_or("h264") {
            "h264" => false,
            "hevc" => true,
            other => {
                return Err(Failure::usage(format!(
                    "codec is h264 or hevc, not {other:?}"
                )));
            }
        };
        Ok(Self {
            fps,
            cursor: cursor.unwrap_or(true),
            hevc,
            clicks: clicks.unwrap_or(false),
        })
    }

    /// The request that asks an agent for it.
    #[must_use]
    pub fn request(self) -> Value {
        let mut v = json!({ "op": "record", "fps": self.fps, "cursor": self.cursor,
                            "codec": if self.hevc { "hevc" } else { "h264" } });
        // Only when asked: an agent from before click rings reads the request it always did.
        if let (true, Value::Object(m)) = (self.clicks, &mut v) {
            m.insert("clicks".into(), json!(true));
        }
        v
    }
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
    fps: Option<u64>,
    cursor: Option<bool>,
    codec: Option<String>,
    clicks: Option<bool>,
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
            "record" => Op::Record(
                Recording::new(w.fps, w.cursor, w.codec.as_deref(), w.clicks)
                    .map_err(|f| (id.clone(), f))?,
            ),
            "record.stop" => Op::RecordStop,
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

/// Reads an answer's error back into a failure, when it carries one. The codes an agent answers
/// (§4: `timeout`, `usage`, `exists`, `unsupported`) keep their name; any other is `guest`.
#[must_use]
pub fn answer_failure(v: &Value) -> Option<Failure> {
    let e = v.get("error")?;
    let code = match e.get("code").and_then(Value::as_str) {
        Some("timeout") => Code::Timeout,
        Some("usage") => Code::Usage,
        Some("exists") => Code::Exists,
        Some("unsupported") => Code::Unsupported,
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
