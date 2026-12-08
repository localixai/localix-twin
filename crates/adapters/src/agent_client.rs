//! The host's side of the agent's protocol (docs/CONTRACT.md T17, T18, T38): one connection per
//! use, a request written, its answer read back by id; for `sh`, frames both ways until it ends.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::os::unix::net::UnixStream;
use std::time::Duration;
use twin_core::agent_wire::answer_failure;
use twin_core::code::{Code, Failure};
use twin_core::shell::{Frame, Input, Stream, input_frame, parse_frame};
use twin_core::url::AgentUrl;

const CONNECT: Duration = Duration::from_secs(4);

fn unreachable(url: &AgentUrl, why: &str) -> Failure {
    Failure::new(
        Code::Unreachable,
        format!("the agent at {} does not answer: {why}", url.to_text()),
    )
}

/// Sends `request` (an object without an id) and returns the answer's fields.
///
/// # Errors
/// `unreachable` when the agent does not answer, or the failure the agent answered with.
pub fn call(url: &AgentUrl, mut request: Value) -> Result<Value, Failure> {
    if let Value::Object(m) = &mut request {
        m.insert("id".into(), json!(1));
    }
    let line = format!("{request}\n");
    let reply = match url {
        AgentUrl::Tcp { host, port, .. } => {
            let addr = (host.as_str(), *port)
                .to_socket_addrs()
                .map_err(|e| unreachable(url, &e.to_string()))?
                .next()
                .ok_or_else(|| unreachable(url, "no address"))?;
            let s = TcpStream::connect_timeout(&addr, CONNECT)
                .map_err(|e| unreachable(url, &e.to_string()))?;
            exchange(
                url,
                s.try_clone()
                    .map_err(|e| unreachable(url, &e.to_string()))?,
                s,
                &line,
            )?
        }
        AgentUrl::Unix { path } => {
            let s = UnixStream::connect(path).map_err(|e| unreachable(url, &e.to_string()))?;
            exchange(
                url,
                s.try_clone()
                    .map_err(|e| unreachable(url, &e.to_string()))?,
                s,
                &line,
            )?
        }
        AgentUrl::Vsock { .. } => {
            return Err(Failure::new(
                Code::Unsupported,
                "a vsock agent is reached through its twin's engine",
            ));
        }
    };
    match answer_failure(&reply) {
        Some(f) => Err(f),
        None => Ok(reply),
    }
}

fn exchange(
    url: &AgentUrl,
    mut w: impl Write,
    r: impl std::io::Read,
    line: &str,
) -> Result<Value, Failure> {
    w.write_all(line.as_bytes())
        .and_then(|()| w.flush())
        .map_err(|e| unreachable(url, &e.to_string()))?;
    let mut text = String::new();
    BufReader::new(r)
        .read_line(&mut text)
        .map_err(|e| unreachable(url, &e.to_string()))?;
    if text.is_empty() {
        return Err(unreachable(url, "it closed the connection"));
    }
    serde_json::from_str(&text).map_err(|e| {
        Failure::new(
            Code::Guest,
            format!("the agent answered something else: {e}"),
        )
    })
}

type Halves = (Box<dyn std::io::Read + Send>, Box<dyn Write + Send>);

/// A connection to the agent, as its read and write halves.
fn connect(url: &AgentUrl) -> Result<Halves, Failure> {
    let e = |e: std::io::Error| unreachable(url, &e.to_string());
    match url {
        AgentUrl::Tcp { host, port, .. } => {
            let addr = (host.as_str(), *port)
                .to_socket_addrs()
                .map_err(e)?
                .next()
                .ok_or_else(|| unreachable(url, "no address"))?;
            let s = TcpStream::connect_timeout(&addr, CONNECT).map_err(e)?;
            Ok((Box::new(s.try_clone().map_err(e)?), Box::new(s)))
        }
        AgentUrl::Unix { path } => {
            let s = UnixStream::connect(path).map_err(e)?;
            Ok((Box::new(s.try_clone().map_err(e)?), Box::new(s)))
        }
        AgentUrl::Vsock { .. } => Err(Failure::new(
            Code::Unsupported,
            "a vsock agent is reached through its twin's engine",
        )),
    }
}

/// Copies `input` to the command as frames, then says it ended.
fn feed(mut input: Box<dyn std::io::Read + Send>, mut w: Box<dyn Write + Send>) {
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
    mut request: Value,
    input: Option<Box<dyn std::io::Read + Send>>,
    on: &mut dyn FnMut(Stream, &[u8]),
) -> Result<(i32, u64), Failure> {
    if let Value::Object(m) = &mut request {
        m.insert("id".into(), json!(1));
    }
    let (r, mut w) = connect(url)?;
    writeln!(w, "{request}")
        .and_then(|()| w.flush())
        .map_err(|e| unreachable(url, &e.to_string()))?;
    // Held until the end: the agent reads the socket closing as the host hanging up.
    let _held = match input {
        Some(i) => {
            let _ = std::thread::Builder::new()
                .name("twin-sh-input".into())
                .spawn(move || feed(i, w));
            None
        }
        None => {
            let _ = writeln!(w, "{}", input_frame(&Input::Eof)).and_then(|()| w.flush());
            Some(w)
        }
    };
    for line in BufReader::new(r).lines() {
        let line = line.map_err(|e| unreachable(url, &e.to_string()))?;
        match parse_frame(&line)? {
            Frame::Output(s, b) => on(s, &b),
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
    mut request: Value,
    on: &mut dyn FnMut(twin_vz::Piece<'_>) -> Result<(), Failure>,
) -> Result<twin_core::video_wire::VideoDone, Failure> {
    use twin_core::video_wire::{VideoFrame, parse};
    if let Value::Object(m) = &mut request {
        m.insert("id".into(), json!(1));
    }
    let (r, mut w) = connect(url)?;
    writeln!(w, "{request}")
        .and_then(|()| w.flush())
        .map_err(|e| unreachable(url, &e.to_string()))?;
    for line in BufReader::new(r).lines() {
        let line = line.map_err(|e| unreachable(url, &e.to_string()))?;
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
