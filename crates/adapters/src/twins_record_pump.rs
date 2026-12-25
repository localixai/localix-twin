//! The pump of a recording (docs/CONTRACT.md T49): the process `record start` leaves running. It holds
//! the macOS agent's stream, or encodes the screen's frames itself for any other twin
//! (`twins_record_host`), and writes the file until the recording ends; then it leaves the acts file
//! beside the video, the live camera's film when asked (T51), and the outcome for `stop`.

use super::{DONE, READY, STATE, Stopped, host, lock_file, stopped};
use crate::screen::Session;
use crate::store::write_atomic;
use crate::twins::Twins;
use crate::twins_agent::agent;
use crate::twins_record_host::{by_host, pump};
use crate::{agent_client, clock, tape, twins_film};
use serde_json::{Value, json};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use twin_core::agent_wire::error_answer;
use twin_core::camera::Lens;
use twin_core::code::{Code, Failure};
use twin_core::record::Record;
use twin_core::video_wire::VideoDone;

impl Twins {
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
        let leave = |outcome: &Value| write_atomic(&dir.join(DONE), outcome.to_string().as_bytes());
        // Until the recording has an outcome: a pump that is killed, or whose disk has no room left
        // for one, leaves this to the next `stop`.
        leave(&error_answer(&Value::Null, &unsaid(path)))?;
        let state =
            json!({ "path": path, "pid": std::process::id(), "startedAt": clock::unix_now() });
        write_atomic(&dir.join(STATE), state.to_string().as_bytes())?;
        tape::start(&dir)?;
        let began = clock::unix_ms();
        let made = stream(&rec, &dir, path, request, ready);
        let outcome = match &made {
            Ok((d, first)) => twins_film::ended(&dir, path, *d, first.unwrap_or(began), fps, lens),
            Err(f) => {
                let _ = tape::take(&dir);
                error_answer(&Value::Null, f)
            }
        };
        leave(&outcome)?;
        let _ = std::fs::remove_file(dir.join(STATE));
        drop(lock);
        made.map(|(done, _)| stopped(&outcome, done))
    }
}

/// All there is to say of a recording into `path` that ended with no word on how.
fn unsaid(path: &Path) -> Failure {
    Failure::new(
        Code::Engine,
        format!(
            "the recording ended and its outcome was not written, as when the disk is full or the \
             recorder was killed; what there is of it is in {}",
            path.display()
        ),
    )
}

/// Records `rec`'s screen into a new file at `path`, telling `ready` once it holds its first bytes;
/// answers what it holds, and when its first frame was taken where that was said. A file that got
/// nothing does not stay.
fn stream(
    rec: &Record,
    dir: &Path,
    path: &Path,
    request: Value,
    ready: &mut dyn Write,
) -> Result<(VideoDone, Option<u64>), Failure> {
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| host(path, &e))?;
    let mut say = || {
        let _ = writeln!(ready, "{READY}").and_then(|()| ready.flush());
    };
    let made = if by_host(rec) {
        Session::connect(&rec.screen)
            .and_then(|session| pump(&session, dir, &request, file, &mut say))
            .map(|p| (p.done, Some(p.first)))
    } else {
        let (mut wrote, mut first) = (false, None);
        let mut take = |piece: twin_vz::Piece<'_>| {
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
                say();
            }
            Ok(())
        };
        let done = agent(rec).and_then(|url| agent_client::record(url, request, &mut take));
        let _ = file.sync_all();
        done.map(|d| (d, first))
    };
    if std::fs::metadata(path).map_or(0, |m| m.len()) == 0 {
        let _ = std::fs::remove_file(path);
    }
    made
}
