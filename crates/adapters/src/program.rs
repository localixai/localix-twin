//! Running a program for the agent (docs/CONTRACT.md T25): its own process group, standard input
//! given, both outputs read at once and cut past 16 MiB, and the whole group killed at its
//! timeout. Waiting is on the program's end or the deadline, never a timer loop.

use crate::clock::{ms_since, now};
use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;
use std::io::{Read, Write};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Duration;
use twin_core::agent_wire::{ExecResult, MAX_OUTPUT};
use twin_core::code::{Code, Failure};

/// What to run.
pub struct Program<'a> {
    /// The program and its arguments.
    pub argv: &'a [String],
    /// The working directory.
    pub cwd: Option<&'a str>,
    /// Variables added to the environment.
    pub env: &'a std::collections::BTreeMap<String, String>,
    /// Standard input.
    pub stdin: Option<&'a str>,
    /// Milliseconds before it is killed.
    pub timeout_ms: Option<u64>,
}

fn spawn_err(argv0: &str, e: &std::io::Error) -> Failure {
    Failure::new(Code::Guest, format!("cannot run {argv0}: {e}"))
}

/// Reads a stream to its end, keeping at most `MAX_OUTPUT` bytes.
fn drain(mut r: impl Read + Send + 'static) -> std::io::Result<JoinHandle<(Vec<u8>, bool)>> {
    std::thread::Builder::new()
        .name("twin-output".into())
        .spawn(move || {
            let mut kept = Vec::new();
            let mut cut = false;
            let mut chunk = vec![0u8; 64 * 1024];
            while let Ok(n) = r.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                let room = MAX_OUTPUT.saturating_sub(kept.len());
                kept.extend_from_slice(chunk.get(..n.min(room)).unwrap_or_default());
                cut |= n > room;
            }
            (kept, cut)
        })
}

/// Runs the program to its end or its timeout.
///
/// # Errors
/// `guest` when it cannot start, `timeout` when it ran too long (it is killed).
pub fn run(p: &Program<'_>) -> Result<ExecResult, Failure> {
    let start = now();
    let (argv0, args) = p
        .argv
        .split_first()
        .ok_or_else(|| Failure::usage("an empty argv"))?;
    let mut cmd = Command::new(argv0);
    cmd.args(args)
        .envs(p.env)
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = p.cwd {
        cmd.current_dir(dir);
    }
    let mut child = cmd.spawn().map_err(|e| spawn_err(argv0, &e))?;
    let pid = child.id();
    let (Some(out), Some(err)) = (child.stdout.take(), child.stderr.take()) else {
        return Err(Failure::new(Code::Guest, "no pipes to the program"));
    };
    let out = drain(out).map_err(|e| spawn_err(argv0, &e))?;
    let err = drain(err).map_err(|e| spawn_err(argv0, &e))?;
    if let Some(mut input) = child.stdin.take() {
        let text = p.stdin.unwrap_or_default().to_owned();
        let _ = std::thread::Builder::new()
            .name("twin-input".into())
            .spawn(move || {
                let _ = input.write_all(text.as_bytes());
            });
    }
    let (tx, rx) = mpsc::channel();
    let _ = std::thread::Builder::new()
        .name("twin-wait".into())
        .spawn(move || {
            let _ = tx.send(child.wait());
        });
    let waited = match p.timeout_ms {
        Some(ms) => rx.recv_timeout(Duration::from_millis(ms)).ok(),
        None => rx.recv().ok(),
    };
    let Some(status) = waited else {
        if let Ok(group) = i32::try_from(pid) {
            let _ = killpg(Pid::from_raw(group), Signal::SIGKILL);
        }
        return Err(Failure::new(
            Code::Timeout,
            format!(
                "{argv0} ran longer than {} ms and was killed",
                p.timeout_ms.unwrap_or(0)
            ),
        ));
    };
    let status = status.map_err(|e| spawn_err(argv0, &e))?;
    let (stdout, cut_out) = out.join().unwrap_or_default();
    let (stderr, cut_err) = err.join().unwrap_or_default();
    Ok(ExecResult {
        exit: status
            .code()
            .unwrap_or_else(|| status.signal().map_or(-1, |s| 128 + s)),
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
        ms: ms_since(start),
        truncated: cut_out || cut_err,
    })
}
