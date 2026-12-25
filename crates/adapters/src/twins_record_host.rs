//! Recording a twin's screen on this Mac (T49), for every twin with no macOS agent inside: Linux,
//! Android, iPhone, an attached screen. The pump holds its own screen session and gives each frame
//! the screen draws to the host's encoder, at most `fps` a second; a frame that comes sooner than
//! that waits for the next slot, so the video always ends on what the screen last showed. A still
//! screen repeats its picture twice a second, as the file's segments close only on a later frame. `stop`
//! speaks to the pump on a socket in the twin's folder. Every wait is on an event or a deadline,
//! never a poll (LS-EVT-1).

use crate::clock;
use crate::screen::{Next, Session};
use serde_json::Value;
use std::fs::File;
use std::io::{self, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_core::frame::Frame;
use twin_core::record::{Os, Record};
use twin_core::video_wire::VideoDone;
use twin_vz::{Codec, FrameEncoder, Piece};

/// The socket `stop` speaks to, in the twin's folder.
const SOCK: &str = "record.sock";
/// How long the screen may take to send its first whole frame, and the encoder its first bytes.
const FIRST: Duration = Duration::from_secs(15);
/// The longest a still screen goes without a frame in the video, as a macOS guest's recording.
const STILL_MS: u64 = 500;

/// Whether `rec` is recorded on this Mac: all but a macOS twin whose agent records inside.
pub(crate) fn by_host(rec: &Record) -> bool {
    !(rec.os == Os::Macos && rec.agent.is_some())
}

/// Asks the pump of the twin in `dir` to end the recording.
///
/// # Errors
/// `engine` when the pump does not answer.
pub(crate) fn ask_stop(dir: &Path) -> Result<(), Failure> {
    let path = dir.join(SOCK);
    UnixStream::connect(&path)
        .and_then(|mut s| s.write_all(b"stop\n"))
        .map_err(|e| Failure::new(Code::Engine, format!("the recorder does not answer: {e}")))
}

fn ms(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

fn engine(e: &twin_vz::VzError) -> Failure {
    Failure::new(Code::Engine, e.0.clone())
}

fn unwritten(e: &io::Error) -> Failure {
    Failure::new(Code::Engine, format!("the video cannot be written: {e}"))
}

/// Where the encoder's bytes go, and the first failure to write them: a hole in the file spoils
/// what follows it, so nothing is written after one and the recording ends with it.
struct Out<W> {
    file: W,
    bytes: u64,
    failed: Option<Failure>,
}

impl<W: Write> Out<W> {
    /// Writes `b`; whether there is news for the recording: the first bytes, or a failure.
    fn take(&mut self, b: &[u8]) -> bool {
        if self.failed.is_some() {
            return false;
        }
        if let Err(e) = self.file.write_all(b) {
            self.failed = Some(unwritten(&e));
            return true;
        }
        let first = self.bytes == 0;
        self.bytes += b.len() as u64;
        first
    }

    /// The bytes written so far.
    ///
    /// # Errors
    /// The first failure to write.
    fn written(&self) -> Result<u64, Failure> {
        self.failed.clone().map_or(Ok(self.bytes), Err)
    }
}

fn lock<W>(out: &Mutex<Out<W>>) -> MutexGuard<'_, Out<W>> {
    out.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the pump made: the video's numbers and when its first frame was taken (Unix ms).
pub(crate) struct Pumped {
    pub done: VideoDone,
    pub first: u64,
}

/// Records `session` into `file` until `stop`, printing `ready` once the file holds its first
/// bytes.
///
/// # Errors
/// No frame from the screen, the encoder's failure, a file that cannot be written to its end (a
/// full disk), or a socket that cannot be made.
pub(crate) fn pump(
    session: &Session,
    dir: &Path,
    request: &Value,
    file: File,
    ready: &mut dyn FnMut(),
) -> Result<Pumped, Failure> {
    let fps = request
        .get("fps")
        .and_then(Value::as_u64)
        .and_then(|f| u32::try_from(f).ok())
        .unwrap_or(60)
        .clamp(1, 120);
    let codec = if request.get("codec").and_then(Value::as_str) == Some("hevc") {
        Codec::Hevc
    } else {
        Codec::H264
    };
    let stopped = listen(dir, session)?;
    let synced = file.try_clone();
    let result = record(session, fps, codec, file, &stopped, ready).and_then(|pumped| {
        synced
            .and_then(|f| f.sync_all())
            .map_err(|e| unwritten(&e))
            .map(|()| pumped)
    });
    let _ = std::fs::remove_file(dir.join(SOCK));
    result
}

/// The stop socket: a thread that sets the flag and wakes the session when `stop` speaks.
fn listen(dir: &Path, session: &Session) -> Result<Arc<AtomicBool>, Failure> {
    let path = dir.join(SOCK);
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path)
        .map_err(|e| Failure::new(Code::Engine, format!("{}: {e}", path.display())))?;
    let stopped = Arc::new(AtomicBool::new(false));
    let (flag, waker) = (Arc::clone(&stopped), session.waker());
    std::thread::Builder::new()
        .name("twin-record-stop".into())
        .spawn(move || {
            if listener.accept().is_ok() {
                flag.store(true, Ordering::SeqCst);
                waker.wake();
            }
        })
        .map_err(|e| Failure::new(Code::Engine, format!("cannot listen for stop: {e}")))?;
    Ok(stopped)
}

/// Pushes `f` at `at`, the encoder made on the first frame.
fn push(
    enc: &mut Option<FrameEncoder>,
    make: &mut dyn FnMut(u32, u32) -> Result<FrameEncoder, Failure>,
    f: &Frame,
    at: u64,
) -> Result<bool, Failure> {
    if enc.is_none() {
        *enc = Some(make(f.width(), f.height())?);
    }
    let Some(e) = enc.as_mut() else {
        return Ok(false);
    };
    let stride = usize::try_from(f.width()).unwrap_or(0) * 4;
    e.push(f.pixels(), f.width(), f.height(), stride, at)
        .map_err(|e| engine(&e))
}

fn record<W: Write + Send + 'static>(
    session: &Session,
    fps: u32,
    codec: Codec,
    file: W,
    stopped: &AtomicBool,
    ready: &mut dyn FnMut(),
) -> Result<Pumped, Failure> {
    let out = Arc::new(Mutex::new(Out {
        file,
        bytes: 0,
        failed: None,
    }));
    let waker = session.waker();
    let mut make = |w: u32, h: u32| {
        let (out, waker) = (Arc::clone(&out), waker.clone());
        let sink: twin_vz::Sink = Box::new(move |piece| {
            if let Piece::Bytes(b) = piece
                && lock(&out).take(b)
            {
                waker.wake();
            }
        });
        FrameEncoder::new(codec, fps, w, h, sink).map_err(|e| engine(&e))
    };
    let gap = u64::from(1000 / fps).max(1);
    let mut enc: Option<FrameEncoder> = None;
    // The first frame starts the video and the clock.
    let start = clock::unix_ms();
    let after = match session.next_frame(0, u64::MAX, clock::now() + FIRST, |f| {
        push(&mut enc, &mut make, f, start)
    })? {
        Next::Frame(pushed, drawn) => {
            pushed?;
            drawn
        }
        Next::Woken(_) | Next::Timeout => {
            return Err(Failure::new(
                Code::Timeout,
                "the screen sent no whole frame in time",
            ));
        }
    };
    let (mut after, mut nudges, mut last, mut pending) = (after, 0, start, false);
    let mut announced = false;
    while !stopped.load(Ordering::SeqCst) {
        let written = lock(&out).written()?;
        if !announced {
            if written > 0 {
                ready();
                announced = true;
            } else if clock::unix_ms() > start + ms(FIRST) {
                return Err(Failure::new(
                    Code::Engine,
                    "the encoder wrote nothing in time",
                ));
            }
        }
        let until = last + if pending { gap } else { STILL_MS };
        let wait = Duration::from_millis(until.saturating_sub(clock::unix_ms()));
        let next = session.next_frame(after, nudges, clock::now() + wait, |f| {
            let now = clock::unix_ms();
            if now < last + gap {
                return Ok(None);
            }
            push(&mut enc, &mut make, f, now).map(|ok| ok.then_some(now))
        })?;
        match next {
            Next::Frame(pushed, drawn) => {
                after = drawn;
                match pushed? {
                    Some(at) => (last, pending) = (at, false),
                    None => pending = true,
                }
            }
            Next::Woken(n) => nudges = n,
            Next::Timeout => {
                // A frame waited for its slot, or the screen stood still: take what it shows now.
                // A picture the encoder had no room for still uses the slot, so this never spins.
                let tried = clock::unix_ms();
                last = take_now(session, &mut enc, &mut make)?.unwrap_or(tried);
                pending = false;
            }
        }
    }
    // The video lasts until the stop, on what the screen showed last.
    if let Some(at) = take_now(session, &mut enc, &mut make)? {
        last = at;
    }
    let Some(enc) = enc else {
        return Err(Failure::new(Code::Engine, "no frame came from the screen"));
    };
    let stats = enc.finish().map_err(|e| engine(&e))?;
    let bytes = lock(&out).written()?;
    let _ = last;
    Ok(Pumped {
        done: VideoDone {
            frames: stats.frames,
            ms: stats.ms,
            bytes,
            width: stats.width,
            height: stats.height,
        },
        first: start,
    })
}

/// Pushes the frame the screen shows now, stamped now.
fn take_now(
    session: &Session,
    enc: &mut Option<FrameEncoder>,
    make: &mut dyn FnMut(u32, u32) -> Result<FrameEncoder, Failure>,
) -> Result<Option<u64>, Failure> {
    let now = clock::unix_ms();
    match session.next_frame(0, u64::MAX, clock::now() + Duration::from_secs(1), |f| {
        push(enc, make, f, now)
    })? {
        Next::Frame(pushed, _) => Ok(pushed?.then_some(now)),
        Next::Woken(_) | Next::Timeout => Ok(None),
    }
}

#[cfg(test)]
#[path = "twins_record_host_tests.rs"]
mod tests;
