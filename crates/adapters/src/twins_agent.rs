//! The operations that go through a twin's agent (docs/CONTRACT.md T17, T18, T20): running a
//! program, copying files (directories through `twins_tree`), and applying a style plan step by
//! step.

use crate::agent_client::{Endpoint, call};
use crate::engine::for_kind;
use crate::png_file;
use crate::twins::Twins;
use crate::twins_tree::Copied;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use std::path::Path;
use twin_core::agent_wire::ExecResult;
use twin_core::code::{Code, Failure};
use twin_core::plan::{Action, Source, Step};
use twin_core::profile::{Profile, rgb};
use twin_core::record::{Os, Record};
use twin_core::styling;

/// The side of a rendered wallpaper; the desktop scales it.
const WALLPAPER_SIDE: u32 = 64;

impl Twins {
    /// Where the twin's agent answers and the token it asks for (T64).
    ///
    /// # Errors
    /// `unsupported` for a twin without an agent, `engine` when its token cannot be read.
    pub(crate) fn agent(&self, rec: &Record) -> Result<Endpoint, Failure> {
        let url = rec.agent.clone().ok_or_else(|| {
            Failure::new(
                Code::Unsupported,
                format!("{} has no agent: attach it with --agent", rec.name),
            )
        })?;
        let token = for_kind(rec.engine).agent_token(&self.store.dir(&rec.name))?;
        Ok(Endpoint { url, token })
    }
}

fn read_host(path: &str) -> Result<Vec<u8>, Failure> {
    std::fs::read(path).map_err(|e| Failure::new(Code::Usage, format!("{path}: {e}")))
}

/// A profile read from a file.
///
/// # Errors
/// `usage` for a file that cannot be read or a bad profile.
pub fn read_profile(path: &Path) -> Result<Profile, Failure> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| Failure::usage(format!("{}: {e}", path.display())))?;
    Profile::from_json(&text)
}

/// A command line for the twin's shell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShRequest<'a> {
    /// The command line.
    pub command: &'a str,
    /// Where it starts; the agent's home when none.
    pub cwd: Option<&'a str>,
    /// Variables added to its environment.
    pub env: std::collections::BTreeMap<String, String>,
    /// Whether it runs as root.
    pub sudo: bool,
    /// Milliseconds before it is killed.
    pub timeout_ms: Option<u64>,
}

impl Twins {
    /// Runs a program in the twin.
    ///
    /// # Errors
    /// `not_found`, `unsupported` without an agent, `unreachable`, `timeout`, `guest`.
    pub fn exec(
        &self,
        name: &str,
        argv: &[String],
        cwd: Option<&str>,
        timeout_ms: Option<u64>,
    ) -> Result<ExecResult, Failure> {
        let rec = self.record(name)?;
        let mut req = serde_json::Map::new();
        req.insert("op".into(), json!("exec"));
        req.insert("argv".into(), json!(argv));
        if let Some(c) = cwd {
            req.insert("cwd".into(), json!(c));
        }
        if let Some(t) = timeout_ms {
            req.insert("timeoutMs".into(), json!(t));
        }
        let req = Value::Object(req);
        let v = call(&self.agent(&rec)?, req)?;
        let text = |k: &str| {
            v.get(k)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        Ok(ExecResult {
            exit: v
                .get("exit")
                .and_then(Value::as_i64)
                .and_then(|e| i32::try_from(e).ok())
                .unwrap_or(-1),
            stdout: text("stdout"),
            stderr: text("stderr"),
            ms: v.get("ms").and_then(Value::as_u64).unwrap_or(0),
            truncated: v.get("truncated").and_then(Value::as_bool).unwrap_or(false),
        })
    }

    /// Runs a command line in the twin's shell (T38), streaming: `input` becomes its standard
    /// input, `on` hears its output as it comes. Returns the exit code and the time it ran.
    ///
    /// # Errors
    /// `not_found`, `unsupported` without an agent, `unreachable`, `timeout`, `guest`.
    pub fn sh(
        &self,
        name: &str,
        req: &ShRequest<'_>,
        input: Option<Box<dyn std::io::Read + Send>>,
        on: &mut dyn FnMut(twin_core::shell::Stream, &[u8]),
    ) -> Result<(i32, u64), Failure> {
        let rec = self.record(name)?;
        let mut m = serde_json::Map::new();
        m.insert("op".into(), json!("sh"));
        m.insert("command".into(), json!(req.command));
        if let Some(c) = req.cwd {
            m.insert("cwd".into(), json!(c));
        }
        if !req.env.is_empty() {
            m.insert("env".into(), json!(req.env));
        }
        if req.sudo {
            m.insert("sudo".into(), json!(true));
        }
        if let Some(t) = req.timeout_ms {
            m.insert("timeoutMs".into(), json!(t));
        }
        crate::agent_client::sh(&self.agent(&rec)?, Value::Object(m), input, on)
    }

    /// Copies a host file, or a directory whole, into the twin.
    ///
    /// # Errors
    /// `usage` for a host file that cannot be read, then as `exec` or `put_tree`.
    pub fn put(&self, name: &str, local: &str, remote: &str) -> Result<Copied, Failure> {
        let rec = self.record(name)?;
        if Path::new(local).is_dir() {
            return self
                .put_tree(name, Path::new(local), remote)
                .map(|()| Copied::Dir);
        }
        put_bytes(&self.agent(&rec)?, &read_host(local)?, remote).map(|()| Copied::File)
    }

    /// Writes `bytes` to the twin's file `remote`.
    ///
    /// # Errors
    /// As `exec`.
    pub(crate) fn put_data(&self, name: &str, bytes: &[u8], remote: &str) -> Result<(), Failure> {
        let rec = self.record(name)?;
        put_bytes(&self.agent(&rec)?, bytes, remote)
    }

    /// Copies a file, or a directory whole, out of the twin.
    ///
    /// # Errors
    /// `guest` for a remote file that cannot be read, `engine` when the host refuses, then as `exec`.
    pub fn get(&self, name: &str, remote: &str, local: &str) -> Result<Copied, Failure> {
        let rec = self.record(name)?;
        if self.is_remote_dir(name, remote)? {
            return self
                .get_tree(name, remote, Path::new(local))
                .map(|()| Copied::Dir);
        }
        let v = call(&self.agent(&rec)?, json!({ "op": "get", "path": remote }))?;
        let data = v.get("data").and_then(Value::as_str).unwrap_or_default();
        let bytes = STANDARD
            .decode(data)
            .map_err(|e| Failure::new(Code::Guest, format!("the agent sent bad base64: {e}")))?;
        std::fs::write(local, bytes)
            .map_err(|e| Failure::new(Code::Engine, format!("{local}: {e}")))?;
        Ok(Copied::File)
    }

    /// The style plan of a profile file for an OS.
    ///
    /// # Errors
    /// `usage` for a bad profile, `unsupported` for a field the OS cannot do.
    pub fn style_plan(path: &Path, os: Os) -> Result<Vec<Step>, Failure> {
        styling::plan(os, &read_profile(path)?)
    }

    /// Applies a profile file to a twin, step by step, stopping at the first failure.
    ///
    /// # Errors
    /// The failing step, named, or as `exec`.
    pub fn style_apply(&self, name: &str, path: &Path) -> Result<Vec<Step>, Failure> {
        self.apply_profile(name, &read_profile(path)?)
    }

    /// Applies a profile to a twin, step by step, stopping at the first failure.
    ///
    /// # Errors
    /// The failing step, named, or as `exec`.
    pub fn apply_profile(&self, name: &str, profile: &Profile) -> Result<Vec<Step>, Failure> {
        let rec = self.record(name)?;
        let to = self.agent(&rec)?;
        let steps = styling::plan(rec.os, profile)?;
        for step in &steps {
            apply_step(&to, step).map_err(|e| {
                Failure::new(
                    e.code,
                    format!("step {} ({}) failed: {}", step.id, step.what, e.message),
                )
            })?;
        }
        Ok(steps)
    }
}

fn put_bytes(url: &Endpoint, bytes: &[u8], remote: &str) -> Result<(), Failure> {
    call(
        url,
        json!({ "op": "put", "path": remote, "data": STANDARD.encode(bytes) }),
    )
    .map(|_| ())
}

fn apply_step(url: &Endpoint, step: &Step) -> Result<(), Failure> {
    match &step.action {
        Action::Argv(argv) => {
            let v = call(url, json!({ "op": "exec", "argv": argv }))?;
            let exit = v.get("exit").and_then(Value::as_i64).unwrap_or(-1);
            if exit == 0 {
                Ok(())
            } else {
                let err = v
                    .get("stderr")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .trim()
                    .to_owned();
                Err(Failure::new(
                    Code::Guest,
                    format!(
                        "exit {exit}{}",
                        if err.is_empty() {
                            String::new()
                        } else {
                            format!(": {err}")
                        }
                    ),
                ))
            }
        }
        Action::Put { source, to } => {
            let bytes = match source {
                Source::Color(c) => png_file::solid(rgb(c), WALLPAPER_SIDE, WALLPAPER_SIDE)?,
                Source::Path(p) => read_host(p)?,
            };
            put_bytes(url, &bytes, to)
        }
    }
}
