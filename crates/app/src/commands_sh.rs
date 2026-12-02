//! `twin sh` (docs/CONTRACT.md T38): a command line in the twin's shell, its output passed through
//! as it comes and its exit code made `twin`'s; with `--json`, one answer when it ends.

use crate::cli::Args;
use crate::commands::{Done, exec_json, num, out};
use std::collections::BTreeMap;
use std::io::{IsTerminal, Read, Write};
use twin_adapters::twins::Twins;
use twin_adapters::twins_agent::ShRequest;
use twin_core::agent_wire::ExecResult;
use twin_core::code::Failure;
use twin_core::shell::Stream;

/// `--env K=V,K2=V2`.
fn env(a: &Args) -> Result<BTreeMap<String, String>, Failure> {
    a.value("--env")
        .map(|s| s.split(',').filter(|x| !x.is_empty()))
        .into_iter()
        .flatten()
        .map(|kv| {
            kv.split_once('=')
                .map(|(k, v)| (k.to_owned(), v.to_owned()))
                .ok_or_else(|| Failure::usage(format!("--env {kv:?}: K=V")))
        })
        .collect()
}

/// Runs `twin sh`.
///
/// # Errors
/// A bad flag, or the command's failure to run.
pub(crate) fn run(twins: &Twins, a: &Args) -> Result<Done, Failure> {
    let command = a.rest.join(" ");
    if command.trim().is_empty() {
        return Err(Failure::usage(
            "sh needs a command: twin sh <name> -- <command>",
        ));
    }
    let req = ShRequest {
        command: &command,
        cwd: a.value("--cwd"),
        env: env(a)?,
        sudo: a.has("--sudo"),
        timeout_ms: a
            .value("--timeout")
            .map(|t| num("--timeout", t))
            .transpose()?,
    };
    let stdin = std::io::stdin();
    let input: Option<Box<dyn Read + Send>> = if stdin.is_terminal() {
        None
    } else {
        Some(Box::new(stdin))
    };
    if a.json {
        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
        let (exit, ms) = twins.sh(a.at(0), &req, input, &mut |s, b| match s {
            Stream::Out => stdout.extend_from_slice(b),
            Stream::Err => stderr.extend_from_slice(b),
        })?;
        let r = ExecResult {
            exit,
            stdout: String::from_utf8_lossy(&stdout).into_owned(),
            stderr: String::from_utf8_lossy(&stderr).into_owned(),
            ms,
            truncated: false,
        };
        return out(exec_json(&r), "");
    }
    let (mut o, mut e) = (std::io::stdout(), std::io::stderr());
    let (exit, _) = twins.sh(a.at(0), &req, input, &mut |s, b| {
        let _ = match s {
            Stream::Out => o.write_all(b).and_then(|()| o.flush()),
            Stream::Err => e.write_all(b).and_then(|()| e.flush()),
        };
    })?;
    Ok(Done::Exited(exit))
}
