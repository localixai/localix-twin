//! The agent's recording (T50): one at a time, streamed as `{id, first}` then `{id, chunk}` on
//! the connection that asked for it, ended by `record.stop` from any connection or by that connection closing; the
//! capture itself is `twin_vz::record`.

use crate::agent_shell::Writer;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use twin_core::agent_wire::{Recording, error_answer};
use twin_core::code::{Code, Failure};
use twin_core::video_wire::{self, VideoDone};

/// How long `record.stop` waits for the last message to go out.
const STOP_WAIT: Duration = Duration::from_secs(60);

/// Why a recording ends.
enum End {
    /// `record.stop`: told once the last message went out.
    Stopped(Sender<()>),
    /// Its own connection closed.
    HungUp,
}

/// The recording in progress, as the way to end it.
static CURRENT: Mutex<Option<Sender<End>>> = Mutex::new(None);

fn send(w: &Writer, v: &Value) {
    let mut w = w.lock().unwrap_or_else(PoisonError::into_inner);
    let _ = writeln!(w, "{v}").and_then(|()| w.flush());
}

fn current() -> std::sync::MutexGuard<'static, Option<Sender<End>>> {
    CURRENT.lock().unwrap_or_else(PoisonError::into_inner)
}

fn spec(r: Recording) -> twin_vz::RecordSpec {
    twin_vz::RecordSpec {
        fps: r.fps,
        cursor: r.cursor,
        codec: if r.hevc {
            twin_vz::Codec::Hevc
        } else {
            twin_vz::Codec::H264
        },
        clicks: r.clicks,
    }
}

fn failed(e: &twin_vz::VzError) -> Failure {
    let code = if cfg!(target_os = "macos") {
        Code::Guest
    } else {
        Code::Unsupported
    };
    Failure::new(code, e.to_string())
}

/// Serves `record` for request `id` on the connection whose remaining lines are `lines` and
/// whose answers go to `w`; returns when the recording ended and its last message went out.
pub fn serve(
    id: &Value,
    r: Recording,
    lines: impl Iterator<Item = std::io::Result<String>> + Send + 'static,
    w: &Writer,
) {
    let (tx, rx) = mpsc::channel::<End>();
    {
        let mut cur = current();
        if cur.is_some() {
            let f = Failure::new(Code::Exists, "a recording is already running");
            return send(w, &error_answer(id, &f));
        }
        *cur = Some(tx.clone());
    }
    let bytes = Arc::new(AtomicU64::new(0));
    let (out, chunk_id, counted) = (Arc::clone(w), id.clone(), Arc::clone(&bytes));
    let sink: twin_vz::Sink = Box::new(move |piece: twin_vz::Piece<'_>| match piece {
        twin_vz::Piece::First => send(&out, &video_wire::first(&chunk_id)),
        twin_vz::Piece::Bytes(b) => {
            counted.fetch_add(
                u64::try_from(b.len()).unwrap_or(u64::MAX),
                Ordering::Relaxed,
            );
            send(&out, &video_wire::chunk(&chunk_id, b));
        }
    });
    let recording = match twin_vz::record(spec(r), sink) {
        Ok(rec) => rec,
        Err(e) => {
            current().take();
            return send(w, &error_answer(id, &failed(&e)));
        }
    };
    let _ = std::thread::Builder::new()
        .name("twin-record-conn".into())
        .spawn(move || {
            lines.take_while(Result::is_ok).for_each(drop);
            let _ = tx.send(End::HungUp);
        });
    let end = rx.recv();
    current().take();
    match recording.stop() {
        Ok(s) => {
            let d = VideoDone {
                frames: s.frames,
                ms: s.ms,
                bytes: bytes.load(Ordering::Relaxed),
                width: s.width,
                height: s.height,
            };
            send(w, &video_wire::done(id, d));
        }
        Err(e) => send(w, &error_answer(id, &failed(&e))),
    }
    if let Ok(End::Stopped(ack)) = end {
        let _ = ack.send(());
    }
}

/// `record.stop`: ends the recording in progress and answers once its last message went out.
///
/// # Errors
/// `not_found` when none runs; `timeout` when it does not end in time.
pub fn stop() -> Result<Value, Failure> {
    let tx = current()
        .clone()
        .ok_or_else(|| Failure::new(Code::NotFound, "no recording is running"))?;
    let (ack, done) = mpsc::channel();
    tx.send(End::Stopped(ack))
        .map_err(|_ended| Failure::new(Code::NotFound, "no recording is running"))?;
    done.recv_timeout(STOP_WAIT)
        .map_err(|_late| Failure::new(Code::Timeout, "the recording did not end in time"))?;
    Ok(json!({ "ok": true }))
}
