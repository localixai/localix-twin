//! A shell command run in the twin (docs/CONTRACT.md T38): the argv that runs it in the guest's
//! shell, and the frames that carry its stream. After an `sh` request the connection belongs to
//! that command: the host sends standard input (`{"in"}`, then `{"eof":true}`), the agent sends
//! output as it comes (`{"id","out"}`, `{"id","err"}`) and the exit last (`{"id","exit","ms"}`).
//! A host that hangs up ends the command.

use crate::code::{Code, Failure};
use crate::record::Os;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The program that runs `command` in the guest's login shell, so `PATH` is what a terminal
/// there has; with `sudo`, as root through `sudo -n` (no prompt), the variables passed by `env`
/// because `sudo` resets them. On Windows PowerShell runs it, and `sudo` changes nothing: the
/// agent already runs elevated (T64).
#[must_use]
pub fn argv(os: Os, command: &str, sudo: bool, env: &BTreeMap<String, String>) -> Vec<String> {
    let shell = match os {
        Os::Macos => "/bin/zsh",
        Os::Linux => "/bin/bash",
        Os::Windows => {
            return ["powershell", "-NoLogo", "-NoProfile", "-Command", command]
                .map(str::to_owned)
                .to_vec();
        }
    };
    let run = [shell, "-l", "-c", command].map(str::to_owned);
    if !sudo {
        return run.to_vec();
    }
    let mut out: Vec<String> = ["/usr/bin/sudo", "-n", "-H", "/usr/bin/env"]
        .map(str::to_owned)
        .to_vec();
    out.extend(env.iter().map(|(k, v)| format!("{k}={v}")));
    out.extend(run);
    out
}

/// How a whole directory travels in and out of a guest (T18, T64): a tar stream through the
/// guest's own shell (`sh`), the guest's path always read from `$TWIN_TREE`, never written into
/// the command's text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tree {
    /// Unpacks standard input into the path, made when missing.
    pub unpack: &'static str,
    /// Packs what the path holds onto standard output.
    pub pack: &'static str,
    /// A program (run with `exec`) that exits 0 when the path is a directory.
    pub is_dir: &'static [&'static str],
}

/// The directory copy of a guest of `os`. On Windows `tar.exe` is the system's own; PowerShell
/// passes a native program's standard input and output through untouched when it is the whole
/// pipeline, so the bytes arrive as they left.
#[must_use]
pub const fn tree(os: Os) -> Tree {
    match os {
        Os::Macos | Os::Linux => Tree {
            unpack: r#"mkdir -p "$TWIN_TREE" && tar -xpf - -C "$TWIN_TREE""#,
            pack: r#"tar --no-xattrs -cf - -C "$TWIN_TREE" ."#,
            is_dir: &["/bin/sh", "-c", r#"test -d "$TWIN_TREE""#],
        },
        Os::Windows => Tree {
            unpack: "New-Item -ItemType Directory -Force -Path $env:TWIN_TREE | Out-Null; \
                     tar.exe -xpf - -C $env:TWIN_TREE; exit $LASTEXITCODE",
            pack: "tar.exe -cf - -C $env:TWIN_TREE .; exit $LASTEXITCODE",
            is_dir: &[
                "powershell",
                "-NoLogo",
                "-NoProfile",
                "-Command",
                "if (Test-Path -LiteralPath $env:TWIN_TREE -PathType Container) { exit 0 } else { exit 1 }",
            ],
        },
    }
}

/// Which output a chunk came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stream {
    /// Standard output.
    Out,
    /// Standard error.
    Err,
}

/// What the host sends after the request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    /// Bytes for the command's standard input.
    Data(Vec<u8>),
    /// Standard input ends.
    Eof,
}

/// The host's frame for `input`.
#[must_use]
pub fn input_frame(input: &Input) -> Value {
    match input {
        Input::Data(b) => json!({ "in": STANDARD.encode(b) }),
        Input::Eof => json!({ "eof": true }),
    }
}

/// Reads one frame the host sent.
///
/// # Errors
/// `usage` for a line that is no input frame.
pub fn parse_input(line: &str) -> Result<Input, Failure> {
    let v: Value =
        serde_json::from_str(line).map_err(|e| Failure::usage(format!("not JSON: {e}")))?;
    if v.get("eof").and_then(Value::as_bool) == Some(true) {
        return Ok(Input::Eof);
    }
    let data = v
        .get("in")
        .and_then(Value::as_str)
        .ok_or_else(|| Failure::usage("an input frame is {\"in\":<base64>} or {\"eof\":true}"))?;
    STANDARD
        .decode(data)
        .map(Input::Data)
        .map_err(|e| Failure::usage(format!("input is not base64: {e}")))
}

/// What the agent sends while and after the command runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Frame {
    /// A chunk of output.
    Output(Stream, Vec<u8>),
    /// The command ended with this code (128 + n for signal n) after `ms`.
    Exit {
        /// The exit code.
        code: i32,
        /// How long it ran.
        ms: u64,
    },
    /// It could not run, or ran too long.
    Failed(Failure),
}

/// The agent's frame for `frame`, carrying the request's `id`.
#[must_use]
pub fn frame(id: &Value, frame: &Frame) -> Value {
    match frame {
        Frame::Output(Stream::Out, b) => json!({ "id": id, "out": STANDARD.encode(b) }),
        Frame::Output(Stream::Err, b) => json!({ "id": id, "err": STANDARD.encode(b) }),
        Frame::Exit { code, ms } => json!({ "id": id, "exit": code, "ms": ms }),
        Frame::Failed(f) => {
            json!({ "id": id, "error": { "code": f.code.as_str(), "message": f.message } })
        }
    }
}

/// Reads one frame the agent sent.
///
/// # Errors
/// `guest` for a line that is no frame.
pub fn parse_frame(line: &str) -> Result<Frame, Failure> {
    let bad = |why: String| Failure::new(Code::Guest, format!("the agent sent {why}"));
    let v: Value = serde_json::from_str(line).map_err(|e| bad(format!("something else: {e}")))?;
    if let Some(f) = crate::agent_wire::answer_failure(&v) {
        return Ok(Frame::Failed(f));
    }
    let chunk = |k: &str| v.get(k).and_then(Value::as_str).map(|t| STANDARD.decode(t));
    if let Some(b) = chunk("out") {
        return b
            .map(|b| Frame::Output(Stream::Out, b))
            .map_err(|e| bad(e.to_string()));
    }
    if let Some(b) = chunk("err") {
        return b
            .map(|b| Frame::Output(Stream::Err, b))
            .map_err(|e| bad(e.to_string()));
    }
    match v
        .get("exit")
        .and_then(Value::as_i64)
        .and_then(|c| i32::try_from(c).ok())
    {
        Some(code) => Ok(Frame::Exit {
            code,
            ms: v.get("ms").and_then(Value::as_u64).unwrap_or(0),
        }),
        None => Err(bad(format!("an unknown frame: {line}"))),
    }
}

#[cfg(test)]
#[path = "shell_tests.rs"]
mod tests;
