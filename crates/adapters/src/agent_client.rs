//! The host's side of the agent's protocol (docs/CONTRACT.md T17, T18, T38): one connection per
//! use, a request written, its answer read back; for `sh`, frames both ways until it ends. What
//! it reads is held to limits: a guest is not trusted to answer, or to stop.

use crate::agent_link::{Halves, Link, connect};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::time::Duration;
use twin_core::agent_wire::{MAX_ANSWER, answer_failure};
use twin_core::code::{Code, Failure};
use twin_core::shell::{Frame, Input, Stream, input_frame, parse_frame};
use twin_core::url::AgentUrl;

pub(crate) fn unreachable(url: &AgentUrl, why: &str) -> Failure {
    Failure::new(
        Code::Unreachable,
        format!("the agent at {} does not answer: {why}", url.to_text()),
    )
}

/// How long past the caller's own timeout the agent's word on it is awaited.
const LATE: Duration = Duration::from_secs(5);

/// What the host holds an agent to: whoever is root in the guest can put another in its place.
struct Limits {
    /// The caller's timeout; an answer not whole by [`LATE`] past it is a `timeout` too.
    timeout_ms: Option<u64>,
    /// The longest line read.
    line: u64,
}

impl Limits {
    fn of(request: &Value) -> Self {
        Self {
            timeout_ms: request.get("timeoutMs").and_then(Value::as_u64),
            // A file has no size limit, so its bytes come as they are.
            line: if request.get("op").and_then(Value::as_str) == Some("get") {
                u64::MAX
            } else {
                u64::try_from(MAX_ANSWER).unwrap_or(u64::MAX)
            },
        }
    }

    /// The failure of a read or a write.
    fn failed(&self, url: &AgentUrl, e: &std::io::Error) -> Failure {
        match (e.kind(), self.timeout_ms) {
            (ErrorKind::WouldBlock | ErrorKind::TimedOut, Some(ms)) => Failure::new(
                Code::Timeout,
                format!("the agent was not done in {ms} ms and a while after"),
            ),
            _ => unreachable(url, &e.to_string()),
        }
    }

    /// The next line, or nothing at the connection's end.
    fn next(&self, url: &AgentUrl, r: &mut impl BufRead) -> Result<Option<String>, Failure> {
        let mut line = String::new();
        let read = r
            .take(self.line)
            .read_line(&mut line)
            .map_err(|e| self.failed(url, &e))?;
        if u64::try_from(read).unwrap_or(u64::MAX) >= self.line {
            return Err(Failure::new(
                Code::Guest,
                format!("the agent sent a line longer than {} bytes", self.line),
            ));
        }
        Ok((read > 0).then_some(line))
    }
}

/// Sends `request` (an object without an id) and returns the answer's fields.
///
/// # Errors
/// `unreachable` when the agent does not answer, `timeout` when it has not answered whole
/// soon after the request's own timeout, or the failure the agent answered with.
pub fn call(url: &AgentUrl, request: Value) -> Result<Value, Failure> {
    let limits = Limits::of(&request);
    let (r, _w) = ask(url, request, &limits)?;
    let text = limits
        .next(url, &mut BufReader::new(r))?
        .ok_or_else(|| unreachable(url, "it closed the connection"))?;
    let reply = serde_json::from_str(&text).map_err(|e| {
        Failure::new(
            Code::Guest,
            format!("the agent answered something else: {e}"),
        )
    })?;
    match answer_failure(&reply) {
        Some(f) => Err(f),
        None => Ok(reply),
    }
}

/// A connection to the agent with `request` sent on it, held from now to the request's timeout.
fn ask(url: &AgentUrl, mut request: Value, limits: &Limits) -> Result<Halves, Failure> {
    if let Value::Object(m) = &mut request {
        m.insert("id".into(), json!(1));
    }
    let held = limits
        .timeout_ms
        .map(|ms| Duration::from_millis(ms).saturating_add(LATE));
    let (r, mut w) = connect(url, held)?;
    r.send(&mut w, &format!("{request}\n"))
        .map_err(|e| limits.failed(url, &e))?;
    Ok((r, w))
}

/// Copies `input` to the command as frames, then says it ended.
fn feed(mut input: Box<dyn Read + Send>, mut w: Link) {
    let mut chunk = vec![0u8; 64 * 1024];
    while let Ok(n) = input.read(&mut chunk) {
        if n == 0 {
            break;
        }
        let data = Input::Data(chunk.get(..n).unwrap_or_default().to_vec());
        if writeln!(w, "{}", input_frame(&data))
            .and_then(|()| w.flush())
            .is_err()
        {
            return;
        }
    }
    let _ = writeln!(w, "{}", input_frame(&Input::Eof)).and_then(|()| w.flush());
}

/// Runs an `sh` request (without an id): `input`, when given, becomes the command's standard
/// input; `on` hears each chunk of output as it comes. Returns the exit code and the time it ran.
///
/// # Errors
/// `unreachable`, or the failure the agent answered with (`timeout`, `guest`).
pub fn sh(
    url: &AgentUrl,
    request: Value,
    input: Option<Box<dyn Read + Send>>,
    on: &mut dyn FnMut(Stream, &[u8]),
) -> Result<(i32, u64), Failure> {
    let limits = Limits::of(&request);
    let (r, mut w) = ask(url, request, &limits)?;
    // Held until the end: the agent reads the socket closing as the host hanging up.
    let _held = match input {
        Some(i) => {
            let _ = std::thread::Builder::new()
                .name("twin-sh-input".into())
                .spawn(move || feed(i, w));
            None
        }
        None => {
            let eof = format!("{}\n", input_frame(&Input::Eof));
            // Refused by an agent that answered and hung up: the reads below say what it was.
            let _ = r.send(&mut w, &eof);
            Some(w)
        }
    };
    let mut r = BufReader::new(r);
    while let Some(line) = limits.next(url, &mut r)? {
        match parse_frame(&line)? {
            Frame::Output(s, b) => r.get_mut().aside(|| on(s, &b)),
            Frame::Exit { code, ms } => return Ok((code, ms)),
            Frame::Failed(f) => return Err(f),
        }
    }
    Err(unreachable(
        url,
        "it closed the connection before the command ended",
    ))
}

/// Streams a recording (T50): sends `request`, hands each chunk of video to `on` in order and
/// returns what the agent said at the end. The connection stays open until then; closing it (an
/// error from `on`, this process ending) ends the recording in the guest.
///
/// # Errors
/// `unreachable`, the failure `on` returned, or the one the agent answered with.
pub fn record(
    url: &AgentUrl,
    request: Value,
    on: &mut dyn FnMut(twin_vz::Piece<'_>) -> Result<(), Failure>,
) -> Result<twin_core::video_wire::VideoDone, Failure> {
    use twin_core::video_wire::{VideoFrame, parse};
    let limits = Limits::of(&request);
    let (r, w) = ask(url, request, &limits)?;
    let mut r = BufReader::new(r);
    while let Some(line) = limits.next(url, &mut r)? {
        match parse(&line)? {
            VideoFrame::First => on(twin_vz::Piece::First)?,
            VideoFrame::Chunk(b) => on(twin_vz::Piece::Bytes(&b))?,
            VideoFrame::Done(d) => return Ok(d),
            VideoFrame::Failed(f) => return Err(f),
        }
    }
    drop(w);
    Err(unreachable(
        url,
        "it closed the connection before the recording ended",
    ))
}
