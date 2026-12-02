//! What a recording keeps of what was done while it ran (T49, T51): the tape, one JSON line per
//! act written by `twin` as it drives the screen, timed by the wall clock in ms; and the acts
//! file beside the video, the same acts timed from the video's first frame, which the camera reads.

use crate::camera::Act;
use crate::code::Failure;
use serde_json::{Value, json};

/// A tape line: the pointer at `(x, y)` on a `screen`, at `at` ms.
#[must_use]
pub fn point(at: u64, x: u16, y: u16, screen: (u32, u32)) -> String {
    json!({ "at": at, "k": "point", "x": x, "y": y, "w": screen.0, "h": screen.1 }).to_string()
}

/// A tape line: a button went down at `(x, y)`.
#[must_use]
pub fn press(at: u64, x: u16, y: u16, screen: (u32, u32)) -> String {
    json!({ "at": at, "k": "press", "x": x, "y": y, "w": screen.0, "h": screen.1 }).to_string()
}

/// A tape line: keys typed from `at` to `until`.
#[must_use]
pub fn typed(at: u64, until: u64) -> String {
    json!({ "at": at, "k": "type", "until": until }).to_string()
}

/// What the acts file holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Acts {
    /// The video's size.
    pub video: (u32, u32),
    /// The screen the acts' points are on.
    pub screen: (u32, u32),
    /// The video's length.
    pub ms: u64,
    /// Its frames a second.
    pub fps: u32,
    /// What was done, timed from the first frame.
    pub acts: Vec<Act>,
}

#[expect(
    clippy::cast_precision_loss,
    reason = "ms of wall time, far below 2^52"
)]
fn ms_from(at: u64, first: u64) -> f64 {
    at as f64 - first as f64
}

/// Turns a tape into the acts file: every act timed from `first` (the wall time of the video's
/// first frame); lines that are not acts are skipped, as a tape cut off mid-line ends in one.
#[must_use]
pub fn acts_file(tape: &str, first: u64, video: (u32, u32), ms: u64, fps: u32) -> Value {
    let mut screen = video;
    let mut acts = Vec::new();
    for v in tape
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
    {
        let n = |k: &str| v.get(k).and_then(Value::as_u64);
        let Some(at) = n("at") else { continue };
        let t = ms_from(at, first);
        match v.get("k").and_then(Value::as_str) {
            Some(k @ ("point" | "press")) => {
                let (Some(x), Some(y)) = (n("x"), n("y")) else {
                    continue;
                };
                if let (Some(w), Some(h)) = (n("w"), n("h")) {
                    screen = (u32::try_from(w).unwrap_or(0), u32::try_from(h).unwrap_or(0));
                }
                acts.push(json!({ "t": t, "k": k, "x": x, "y": y }));
            }
            Some("type") => {
                let until = ms_from(n("until").unwrap_or(at), first);
                acts.push(json!({ "t": t, "k": "type", "until": until }));
            }
            Some(_) | None => {}
        }
    }
    // An agent that does not say the video's size recorded the screen as it is.
    let video = if video.0 == 0 || video.1 == 0 {
        screen
    } else {
        video
    };
    json!({ "video": [video.0, video.1], "screen": [screen.0, screen.1], "ms": ms, "fps": fps,
            "acts": acts })
}

fn pair(v: &Value, k: &str) -> Result<(u32, u32), Failure> {
    let p = v.get(k).and_then(Value::as_array);
    let n = |i: usize| {
        p.and_then(|p| p.get(i))
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
    };
    match (n(0), n(1)) {
        (Some(w), Some(h)) if w > 0 && h > 0 => Ok((w, h)),
        _ => Err(Failure::usage(format!("the acts file has no {k} size"))),
    }
}

/// Reads an acts file back.
///
/// # Errors
/// `usage` for a file without the video's and the screen's sizes.
pub fn read(v: &Value) -> Result<Acts, Failure> {
    let f = |a: &Value, k: &str| a.get(k).and_then(Value::as_f64);
    let acts = v
        .get("acts")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|a| {
                    let t = f(a, "t")?;
                    match a.get("k").and_then(Value::as_str)? {
                        "point" => Some(Act::Point {
                            t,
                            x: f(a, "x")?,
                            y: f(a, "y")?,
                        }),
                        "press" => Some(Act::Press {
                            t,
                            x: f(a, "x")?,
                            y: f(a, "y")?,
                        }),
                        "type" => Some(Act::Type {
                            t,
                            until: f(a, "until").unwrap_or(t),
                            area: None,
                        }),
                        _ => None,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Acts {
        video: pair(v, "video")?,
        screen: pair(v, "screen")?,
        ms: v.get("ms").and_then(Value::as_u64).unwrap_or(0),
        fps: v
            .get("fps")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n > 0)
            .unwrap_or(60),
        acts,
    })
}

#[cfg(test)]
#[path = "camera_tape_tests.rs"]
mod tests;
