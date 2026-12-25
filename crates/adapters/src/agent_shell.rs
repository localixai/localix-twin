//! The agent's `sh` (docs/CONTRACT.md T38): a command in the guest's shell, its own process
//! group, its output sent as it comes, standard input taken from the host's frames, the whole
//! group killed when it runs past its timeout or the host hangs up. A program it left in the
//! background when it ended goes on, unheard.

use crate::clock::{ms_since, now};
use crate::program_output::Outputs;
use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Write;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_core::record::Os;
use twin_core::shell::{self, Frame, Input, Stream};

/// What to run.
pub struct Sh<'a> {
    /// The command line.
    pub command: &'a str,
    /// The working directory, or the agent's home.
    pub cwd: Option<&'a str>,
    /// Variables added to its environment.
    pub env: &'a BTreeMap<String, String>,
    /// Whether it runs as root.
    pub sudo: bool,
    /// Milliseconds before it is killed.
    pub timeout_ms: Option<u64>,
}

/// Where a connection's answers go.
pub(crate) type Writer = Arc<Mutex<dyn Write + Send>>;

fn send(w: &Writer, id: &Value, f: &Frame) {
    let mut w = w.lock().unwrap_or_else(PoisonError::into_inner);
    let _ = writeln!(w, "{}", shell::frame(id, f)).and_then(|()| w.flush());
}

fn kill(pid: u32) {
    if let Ok(group) = i32::try_from(pid) {
        let _ = killpg(Pid::from_raw(group), Signal::SIGKILL);
    }
}

/// Where one stream's chunks go as they come.
struct Out {
    w: Writer,
    id: Value,
    stream: Stream,
}

impl Out {
    fn take(&mut self, chunk: &[u8]) {
        send(
            &self.w,
            &self.id,
            &Frame::Output(self.stream, chunk.to_vec()),
        );
    }
}

fn spawn(sh: &Sh<'_>, home: Option<&Path>) -> Result<Child, Failure> {
    // Android runs the Linux agent, so the build target cannot tell it apart: its system
    // partition can, and it has no bash.
    let os = if cfg!(target_os = "macos") {
        Os::Macos
    } else if Path::new("/system/build.prop").is_file() {
        Os::Android
    } else {
        Os::Linux
    };
    let argv = shell::argv(os, sh.command, sh.sudo, sh.env);
    let (argv0, args) = argv
        .split_first()
        .ok_or_else(|| Failure::usage("no shell"))?;
    let mut cmd = Command::new(argv0);
    cmd.args(args)
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if !sh.sudo {
        cmd.envs(sh.env);
    }
    match (sh.cwd, home) {
        (Some(dir), _) => {
            cmd.current_dir(dir);
        }
        (None, Some(h)) => {
            cmd.current_dir(h);
        }
        (None, None) => {}
    }
    cmd.spawn()
        .map_err(|e| Failure::new(Code::Guest, format!("cannot run {argv0}: {e}")))
}

/// Runs `sh` for request `id`: frames go to `w`, the host's frames come from `lines`. Returns
/// when the command ended and the host hung up, or the host hung up (the command is killed).
pub fn serve(
    id: &Value,
    sh: &Sh<'_>,
    home: Option<&Path>,
    lines: &mut dyn Iterator<Item = std::io::Result<String>>,
    w: &Writer,
) {
    let start = now();
    let mut child = match spawn(sh, home) {
        Ok(c) => c,
        Err(f) => return send(w, id, &Frame::Failed(f)),
    };
    let pid = child.id();
    let (Some(out), Some(err)) = (child.stdout.take(), child.stderr.take()) else {
        kill(pid);
        return send(w, id, &Frame::Failed(Failure::new(Code::Guest, "no pipes")));
    };
    let deadline = sh
        .timeout_ms
        .and_then(|ms| start.checked_add(Duration::from_millis(ms)));
    let to = |stream| Out {
        w: Arc::clone(w),
        id: id.clone(),
        stream,
    };
    let read = Outputs::new(deadline).and_then(|o| {
        let out = o.read(out, to(Stream::Out), Out::take)?;
        let err = o.read(err, to(Stream::Err), Out::take)?;
        Ok((o, [out, err]))
    });
    let (outputs, readers) = match read {
        Ok(r) => r,
        Err(e) => {
            kill(pid);
            let f = Failure::new(Code::Guest, format!("cannot read the command: {e}"));
            return send(w, id, &Frame::Failed(f));
        }
    };
    let mut input = child.stdin.take();
    let done = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel();
    let _ = std::thread::Builder::new()
        .name("twin-sh-wait".into())
        .spawn(move || {
            let _ = tx.send(child.wait());
        });
    let ender = {
        let (w, id, done, timeout) = (Arc::clone(w), id.clone(), Arc::clone(&done), sh.timeout_ms);
        std::thread::Builder::new()
            .name("twin-sh-end".into())
            .spawn(move || {
                let waited = match timeout {
                    Some(ms) => rx.recv_timeout(Duration::from_millis(ms)).ok(),
                    None => rx.recv().ok(),
                };
                let frame = match waited {
                    None => {
                        kill(pid);
                        Frame::Failed(Failure::new(
                            Code::Timeout,
                            format!(
                                "the command ran longer than {} ms and was killed",
                                timeout.unwrap_or(0)
                            ),
                        ))
                    }
                    Some(status) => {
                        // Each reader gives its way to the host back: no output follows the exit.
                        outputs.end();
                        for r in readers {
                            let _ = r.recv();
                        }
                        let code = status.map_or(-1, |s| {
                            s.code()
                                .unwrap_or_else(|| s.signal().map_or(-1, |n| 128 + n))
                        });
                        Frame::Exit {
                            code,
                            ms: ms_since(start),
                        }
                    }
                };
                done.store(true, Ordering::SeqCst);
                send(&w, &id, &frame);
            })
    };
    for line in &mut *lines {
        let Ok(line) = line else { break };
        match shell::parse_input(&line) {
            Ok(Input::Data(b)) => {
                if let Some(i) = input.as_mut() {
                    let _ = i.write_all(&b);
                }
            }
            Ok(Input::Eof) => input = None,
            Err(_) => {}
        }
    }
    // The host hung up: a command still running is killed.
    if !done.load(Ordering::SeqCst) {
        kill(pid);
    }
    if let Ok(e) = ender {
        let _ = e.join();
    }
}
