//! Running a program for the agent (docs/CONTRACT.md T25): its own process group, standard input
//! given, both outputs read at once and cut past 16 MiB, and the whole group killed at its
//! timeout; a program it left in the background holds nothing. Waiting is on the program's end or the deadline, never a timer loop.

use crate::clock::{ms_since, now};
use crate::program_output::Outputs;
use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;
use std::io::Write;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Command, Stdio};
use std::sync::mpsc;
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

/// A stream's first `MAX_OUTPUT` bytes, and whether there were more.
#[derive(Default)]
struct Kept {
    bytes: Vec<u8>,
    cut: bool,
}

impl Kept {
    fn take(&mut self, chunk: &[u8]) {
        let room = MAX_OUTPUT.saturating_sub(self.bytes.len());
        self.bytes
            .extend_from_slice(chunk.get(..chunk.len().min(room)).unwrap_or_default());
        self.cut |= chunk.len() > room;
    }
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
    let deadline = p
        .timeout_ms
        .and_then(|ms| start.checked_add(Duration::from_millis(ms)));
    let outputs = Outputs::new(deadline).map_err(|e| spawn_err(argv0, &e))?;
    let read_err = |e| spawn_err(argv0, &e);
    let out = outputs
        .read(out, Kept::default(), Kept::take)
        .map_err(read_err)?;
    let err = outputs
        .read(err, Kept::default(), Kept::take)
        .map_err(read_err)?;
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
    outputs.end();
    let (stdout, stderr) = (
        out.recv().unwrap_or_default(),
        err.recv().unwrap_or_default(),
    );
    Ok(ExecResult {
        exit: status
            .code()
            .unwrap_or_else(|| status.signal().map_or(-1, |s| 128 + s)),
        stdout: String::from_utf8_lossy(&stdout.bytes).into_owned(),
        stderr: String::from_utf8_lossy(&stderr.bytes).into_owned(),
        ms: ms_since(start),
        truncated: stdout.cut || stderr.cut,
    })
}
