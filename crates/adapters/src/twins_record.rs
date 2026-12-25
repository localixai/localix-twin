//! Recording a twin's screen into a folder on this Mac (T49). A pump, `twin record pump`
//! (`twins_record_pump`), writes the file for as long as the recording runs, under an exclusive
//! lock on `record.lock` in the twin's folder: `start` waits for the pump's first bytes, `stop`
//! asks the agent to end and then waits on the lock, `status` tries it. Nothing polls.

use crate::agent_client;
use crate::clock;
use crate::twins::Twins;
use crate::twins_agent::agent;
use crate::twins_film::Filmed;
use crate::twins_record_host::{ask_stop, by_host};
use crate::vz_runner::spawn;
use serde_json::{Value, json};
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::time::Duration;
use twin_core::agent_wire::{Recording, answer_failure};
use twin_core::camera::Lens;
use twin_core::code::{Code, Failure};
use twin_core::video_wire::{self, VideoDone};

#[path = "twins_record_pump.rs"]
mod pump;

const LOCK: &str = "record.lock";
const STATE: &str = "record.json";
const DONE: &str = "record.done.json";
/// How long `down` and `rm` let a running recording take to end.
pub(crate) const ENDING: Duration = Duration::from_secs(60);
/// What the pump prints once the file holds its first bytes.
pub const READY: &str = "ready";

/// A recording started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Started {
    /// The file it grows.
    pub path: PathBuf,
    /// The pump's process.
    pub pid: u32,
}

/// A recording ended, its file whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stopped {
    /// The file.
    pub path: PathBuf,
    /// What it holds.
    pub done: VideoDone,
    /// The acts file beside it, when it was written.
    pub acts: Option<PathBuf>,
    /// The live camera's film, when it was asked for and made.
    pub film: Option<Filmed>,
    /// Why the film was asked for and not made.
    pub film_error: Option<String>,
}

/// What became of the recording an operation had to end first: none ran, it ended, or why not.
pub type Recorded = Option<Result<Stopped, Failure>>;

/// `failed`, the reason `down` or `rm` stopped at, with what became of the recording ended before
/// it, which no later command would say.
pub(crate) fn with_ended(failed: Failure, recorded: &Recorded) -> Failure {
    let told = match recorded {
        None => return failed,
        Some(Ok(s)) => format!("its recording was ended: {}", s.path.display()),
        Some(Err(f)) => format!("its recording did not end well: {}", f.message),
    };
    Failure::new(failed.code, format!("{}; {told}", failed.message))
}

/// Whether a twin is recording.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// It is not.
    Idle,
    /// It is, into `path`, `bytes` so far, for about `ms`.
    Recording {
        /// The file.
        path: PathBuf,
        /// Its size now.
        bytes: u64,
        /// Since it started.
        ms: u64,
    },
}

fn host(path: &Path, e: &std::io::Error) -> Failure {
    Failure::usage(format!("{}: {e}", path.display()))
}

fn lock_file(dir: &Path) -> Result<File, Failure> {
    let path = dir.join(LOCK);
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(|e| Failure::new(Code::Engine, format!("{}: {e}", path.display())))
}

fn is_recording(dir: &Path) -> Result<bool, Failure> {
    let f = lock_file(dir)?;
    match f.try_lock() {
        Ok(()) => Ok(false),
        Err(TryLockError::WouldBlock) => Ok(true),
        Err(TryLockError::Error(e)) => Err(Failure::new(Code::Engine, e.to_string())),
    }
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

impl Twins {
    fn twin_dir(&self, name: &str) -> Result<PathBuf, Failure> {
        let rec = self.record(name)?;
        Ok(self.store.dir(&rec.name))
    }

    /// Starts recording `name` into a new file in `to`; returns once the file holds its first
    /// bytes.
    ///
    /// # Errors
    /// `not_found`, `exists` while one runs, `usage` for a folder that cannot be written, or the
    /// recorder's failure.
    pub fn record_start(
        &self,
        name: &str,
        to: &Path,
        r: Recording,
        lens: Option<Lens>,
    ) -> Result<Started, Failure> {
        let dir = self.twin_dir(name)?;
        if is_recording(&dir)? {
            return Err(Failure::new(
                Code::Exists,
                format!("{name} is already recording"),
            ));
        }
        if !by_host(&self.record(name)?) {
            self.refresh_agent(name)?;
            self.close_alerts(name);
        }
        std::fs::create_dir_all(to).map_err(|e| host(to, &e))?;
        let to = std::path::absolute(to).map_err(|e| host(to, &e))?;
        let path = to.join(video_wire::file_name(name, clock::unix_now()));
        let exe = std::env::current_exe()
            .map_err(|e| Failure::new(Code::Engine, format!("cannot find twin itself: {e}")))?;
        let mut child = Command::new(exe)
            .args(["record", "pump", name])
            .arg(&path)
            .arg(r.request().to_string())
            .arg(lens.map_or(Value::Null, Lens::to_json).to_string())
            .env("TWIN_HOME", self.store.home())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .map_err(|e| Failure::new(Code::Engine, format!("cannot start the recorder: {e}")))?;
        let pid = child.id();
        let first = child
            .stdout
            .take()
            .and_then(|out| BufReader::new(out).lines().next());
        let _ = std::thread::Builder::new()
            .name("twin-record-reap".into())
            .spawn(move || child.wait());
        let failed = match first {
            Some(Ok(line)) if line == READY => return Ok(Started { path, pid }),
            Some(Ok(line)) => serde_json::from_str::<Value>(&line)
                .ok()
                .and_then(|v| answer_failure(&v))
                .unwrap_or_else(|| Failure::new(Code::Guest, line)),
            Some(Err(_)) | None => {
                Failure::new(Code::Guest, "the recorder ended before it wrote anything")
            }
        };
        // Said here, so not again by the next `stop`; not the word of another that records by now.
        if matches!(is_recording(&dir), Ok(false)) {
            let _ = std::fs::remove_file(dir.join(DONE));
        }
        Err(failed)
    }

    /// Ends a running recording as `record stop` does, before its machine or twin goes away;
    /// none when nothing records. A guest that hangs holds up neither: past `within` the recorder
    /// is left to end by itself.
    pub(crate) fn end_recording(&self, name: &str, within: Duration) -> Recorded {
        let dir = self.twin_dir(name).ok()?;
        if !matches!(is_recording(&dir), Ok(true)) {
            return None;
        }
        let state = read_json(&dir.join(STATE)).unwrap_or(Value::Null);
        let path = state.get("path").and_then(Value::as_str);
        let (twins, who) = (Self::new(self.store.home().to_owned()), name.to_owned());
        let (tx, rx) = channel();
        let asked = spawn("twin-record-end", move || {
            let _ = tx.send(twins.record_stop(&who));
        });
        Some(asked.and_then(|()| {
            rx.recv_timeout(within).unwrap_or_else(|_| {
                Err(Failure::new(
                    Code::Timeout,
                    format!(
                        "it was not whole in {} s, and its recorder was left to end by itself: {}",
                        within.as_secs(),
                        path.unwrap_or("its file is in the folder it was started with")
                    ),
                ))
            })
        }))
    }

    /// Ends the recording and answers once its file is whole.
    ///
    /// # Errors
    /// `not_found` when none runs, the agent's failure, or the recording's own, told once also
    /// when it ended the recording before this call.
    pub fn record_stop(&self, name: &str) -> Result<Stopped, Failure> {
        let rec = self.record(name)?;
        let dir = self.store.dir(&rec.name);
        if !is_recording(&dir)? {
            if let Some(f) = read_json(&dir.join(DONE)).as_ref().and_then(answer_failure) {
                let _ = std::fs::remove_file(dir.join(DONE));
                return Err(f);
            }
            return Err(Failure::new(
                Code::NotFound,
                format!("{name} is not recording"),
            ));
        }
        if by_host(&rec) {
            ask_stop(&dir)?;
        } else {
            agent_client::call(agent(&rec)?, json!({ "op": "record.stop" }))?;
        }
        // The pump holds the lock until the file is whole and its outcome written.
        let lock = lock_file(&dir)?;
        lock.lock()
            .map_err(|e| Failure::new(Code::Engine, e.to_string()))?;
        drop(lock);
        let v = read_json(&dir.join(DONE))
            .ok_or_else(|| Failure::new(Code::Guest, "the recorder left no outcome"))?;
        if let Some(f) = answer_failure(&v) {
            let _ = std::fs::remove_file(dir.join(DONE));
            return Err(f);
        }
        let n = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0);
        let done = VideoDone {
            frames: n("frames"),
            ms: n("ms"),
            bytes: n("bytes"),
            width: 0,
            height: 0,
        };
        Ok(stopped(&v, done))
    }

    /// Whether `name` is recording, and how far.
    ///
    /// # Errors
    /// `not_found`.
    pub fn record_status(&self, name: &str) -> Result<Status, Failure> {
        let dir = self.twin_dir(name)?;
        if !is_recording(&dir)? {
            return Ok(Status::Idle);
        }
        let v = read_json(&dir.join(STATE)).unwrap_or(Value::Null);
        let path = PathBuf::from(v.get("path").and_then(Value::as_str).unwrap_or_default());
        let started = v
            .get("startedAt")
            .and_then(Value::as_u64)
            .unwrap_or_else(clock::unix_now);
        let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
        let ms = clock::unix_now()
            .saturating_sub(started)
            .saturating_mul(1000);
        Ok(Status::Recording { path, bytes, ms })
    }
}

/// A recording's outcome read back from what the pump wrote.
fn stopped(v: &Value, done: VideoDone) -> Stopped {
    let text = |o: &Value, k: &str| o.get(k).and_then(Value::as_str).map(str::to_owned);
    let film = v.get("film").map(|f| {
        let n = |k: &str| f.get(k).and_then(Value::as_u64).unwrap_or(0);
        Filmed {
            path: PathBuf::from(text(f, "path").unwrap_or_default()),
            bytes: n("bytes"),
            frames: n("frames"),
            size: (
                u32::try_from(n("width")).unwrap_or(0),
                u32::try_from(n("height")).unwrap_or(0),
            ),
        }
    });
    Stopped {
        path: PathBuf::from(text(v, "path").unwrap_or_default()),
        done,
        acts: text(v, "acts").map(PathBuf::from),
        film,
        film_error: text(v, "filmError"),
    }
}

#[cfg(test)]
#[path = "twins_record_tests.rs"]
mod tests;
