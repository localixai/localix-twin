//! A recording's messages on the agent's connection (T50): `{id, first}` once the first frame is
//! written, the video's bytes in order as `{id, chunk}`, then `{id, done, frames, ms, bytes, width,
//! height}`, or an error; the agent writes them, the host reads them back.

use crate::agent_wire::{answer, answer_failure};
use crate::code::Failure;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

/// What a finished recording held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VideoDone {
    /// Frames written.
    pub frames: u64,
    /// From the first frame to the last.
    pub ms: u64,
    /// Bytes sent.
    pub bytes: u64,
    /// The video's width in pixels; 0 when the agent did not say.
    pub width: u32,
    /// Its height.
    pub height: u32,
}

/// One message of a recording.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VideoFrame {
    /// The first frame was written: the video's time starts now.
    First,
    /// The next bytes of the fragmented MP4.
    Chunk(Vec<u8>),
    /// The recording ended and every byte went out.
    Done(VideoDone),
    /// The recording failed.
    Failed(Failure),
}

/// `{id, first}`.
#[must_use]
pub fn first(id: &Value) -> Value {
    answer(id, json!({ "first": true }))
}

/// `{id, chunk}`.
#[must_use]
pub fn chunk(id: &Value, bytes: &[u8]) -> Value {
    answer(id, json!({ "chunk": STANDARD.encode(bytes) }))
}

/// `{id, done, frames, ms, bytes}`.
#[must_use]
pub fn done(id: &Value, d: VideoDone) -> Value {
    answer(
        id,
        json!({ "done": true, "frames": d.frames, "ms": d.ms, "bytes": d.bytes,
                "width": d.width, "height": d.height }),
    )
}

/// Reads one message back.
///
/// # Errors
/// `usage` for a line that is none of the three.
pub fn parse(line: &str) -> Result<VideoFrame, Failure> {
    let v: Value =
        serde_json::from_str(line).map_err(|e| Failure::usage(format!("not JSON: {e}")))?;
    if let Some(f) = answer_failure(&v) {
        return Ok(VideoFrame::Failed(f));
    }
    if v.get("first").and_then(Value::as_bool) == Some(true) {
        return Ok(VideoFrame::First);
    }
    if let Some(c) = v.get("chunk").and_then(Value::as_str) {
        let bytes = STANDARD
            .decode(c)
            .map_err(|e| Failure::usage(format!("a chunk is not base64: {e}")))?;
        return Ok(VideoFrame::Chunk(bytes));
    }
    if v.get("done").and_then(Value::as_bool) == Some(true) {
        let n = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0);
        return Ok(VideoFrame::Done(VideoDone {
            frames: n("frames"),
            ms: n("ms"),
            bytes: n("bytes"),
            width: u32::try_from(n("width")).unwrap_or(0),
            height: u32::try_from(n("height")).unwrap_or(0),
        }));
    }
    Err(Failure::usage(
        "a recording's message is first, a chunk, done or an error",
    ))
}

/// The file a recording goes to: `<twin>-<UTC time>.mp4`, `unix` the seconds since 1970.
#[must_use]
pub fn file_name(twin: &str, unix: u64) -> String {
    let days = i64::try_from(unix / 86_400).unwrap_or(0);
    let secs = unix % 86_400;
    // Days to a civil date (proleptic Gregorian), by eras of 400 years.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{twin}-{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z.mp4",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

#[cfg(test)]
#[path = "video_wire_tests.rs"]
mod tests;
