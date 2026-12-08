//! Recording a twin's screen into a folder on this Mac (T49). A pump, `twin record pump`, holds
//! the macOS agent's stream, or encodes the screen's frames itself for any other twin
//! (`twins_record_host`), and writes the file for as long as the recording runs, under an exclusive
//! lock on `record.lock` in the twin's folder: `start` waits for the pump's first bytes, `stop`
//! asks the agent to end and then waits on the lock, `status` tries it. Nothing polls. When the
//! recording ends the pump leaves its acts file beside the video and, when asked, the live
//! camera's film (T51).

use crate::agent_client;
use crate::store::write_atomic;
use crate::twins::Twins;
use crate::twins_agent::agent;
use crate::twins_film::{self, Filmed};
use crate::twins_record_host::{ask_stop, by_host};
use crate::{clock, tape};
use serde_json::{Value, json};
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use twin_core::agent_wire::{Recording, answer_failure, error_answer};
use twin_core::camera::Lens;
use twin_core::code::{Code, Failure};
use twin_core::video_wire::{self, VideoDone};

const LOCK: &str = "record.lock";
const STATE: &str = "record.json";
const DONE: &str = "record.done.json";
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
        match first {
            Some(Ok(line)) if line == READY => Ok(Started { path, pid }),
            Some(Ok(line)) => Err(serde_json::from_str::<Value>(&line)
                .ok()
                .and_then(|v| answer_failure(&v))
                .unwrap_or_else(|| Failure::new(Code::Guest, line))),
            Some(Err(_)) | None => Err(Failure::new(
                Code::Guest,
                "the recorder ended before it wrote anything",
            )),
        }
    }

    /// The pump: streams the recording into `path`, printing [`READY`] to `ready` after the first
    /// bytes, and returns when it ended. Holds the twin's recording lock all along.
    ///
    /// # Errors
    /// `exists` while another runs, `usage` for a file that cannot be written, the agent's failure.
    pub fn record_pump(
        &self,
        name: &str,
        path: &Path,
        request: &str,
        lens: &str,
        ready: &mut dyn Write,
    ) -> Result<Stopped, Failure> {
        let rec = self.record(name)?;
        let dir = self.store.dir(&rec.name);
        let lock = lock_file(&dir)?;
        lock.try_lock()
            .map_err(|_held| Failure::new(Code::Exists, format!("{name} is already recording")))?;
        let request: Value = serde_json::from_str(request)
            .map_err(|e| Failure::usage(format!("not a recording request: {e}")))?;
        let lens: Value = serde_json::from_str(lens).unwrap_or(Value::Null);
        let lens = (!lens.is_null())
            .then(|| Lens::from_json(&lens))
            .transpose()?;
        let fps = request
            .get("fps")
            .and_then(Value::as_u64)
            .and_then(|f| u32::try_from(f).ok())
            .unwrap_or(60);
        tape::start(&dir)?;
        let began = clock::unix_ms();
        let _ = std::fs::remove_file(dir.join(DONE));
        let state =
            json!({ "path": path, "pid": std::process::id(), "startedAt": clock::unix_now() });
        write_atomic(&dir.join(STATE), state.to_string().as_bytes())?;
        let file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)
            .map_err(|e| host(path, &e))?;
        let (result, first) = if by_host(&rec) {
            let session = crate::screen::Session::connect(&rec.screen)?;
            let mut say = || {
                let _ = writeln!(ready, "{READY}").and_then(|()| ready.flush());
            };
            match crate::twins_record_host::pump(&session, &dir, &request, file, &mut say) {
                Ok(p) => (Ok(p.done), Some(p.first)),
                Err(f) => (Err(f), None),
            }
        } else {
            let url = agent(&rec)?.clone();
            let mut file = file;
            let (mut wrote, mut first) = (false, None);
            let result = agent_client::record(&url, request, &mut |piece| {
                let b = match piece {
                    twin_vz::Piece::First => {
                        first = Some(clock::unix_ms());
                        return Ok(());
                    }
                    twin_vz::Piece::Bytes(b) => b,
                };
                file.write_all(b).map_err(|e| host(path, &e))?;
                if !wrote {
                    wrote = true;
                    let _ = writeln!(ready, "{READY}").and_then(|()| ready.flush());
                }
                Ok(())
            });
            let _ = file.sync_all();
            (result, first)
        };
        if std::fs::metadata(path).map_or(0, |m| m.len()) == 0 {
            let _ = std::fs::remove_file(path);
        }
        let outcome = match &result {
            Ok(d) => twins_film::ended(&dir, path, *d, first.unwrap_or(began), fps, lens),
            Err(f) => {
                let _ = tape::take(&dir);
                error_answer(&Value::Null, f)
            }
        };
        write_atomic(&dir.join(DONE), outcome.to_string().as_bytes())?;
        let _ = std::fs::remove_file(dir.join(STATE));
        drop(lock);
        result.map(|done| stopped(&outcome, done))
    }

    /// Ends the recording and answers once its file is whole.
    ///
    /// # Errors
    /// `not_found` when none runs, the agent's failure, or the recording's own.
    pub fn record_stop(&self, name: &str) -> Result<Stopped, Failure> {
        let rec = self.record(name)?;
        let dir = self.store.dir(&rec.name);
        if !is_recording(&dir)? {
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
