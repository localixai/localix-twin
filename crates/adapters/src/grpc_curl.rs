//! The Android emulator's control service reached through curl (docs/CONTRACT.md T60): gRPC is
//! HTTP/2 with framed messages, and macOS's curl speaks HTTP/2 to a local port, so twin needs no
//! HTTP/2 stack of its own. Two long calls serve a running twin: one carries every input event
//! (`streamInputEvent`, written to curl's standard input as it happens), the other every frame
//! (`streamScreenshot`, read from its output as the emulator sends one on each change). The token
//! goes in a header file only the user can read, never on a command line.

use crate::vm_store::LOG;
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use twin_core::code::{Code, Failure};
use twin_core::emulator_wire::{self, Image, SERVICE};
use twin_core::proto;

/// macOS's curl, built with HTTP/2.
const CURL: &str = "/usr/bin/curl";

fn engine(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {e}"))
}

/// A running emulator's control service.
#[derive(Clone, Debug)]
pub struct Service {
    port: u16,
    headers: PathBuf,
}

impl Service {
    /// The service on `port` with `token`; the header file is written into `dir`.
    ///
    /// # Errors
    /// `engine` when the header file cannot be written.
    pub fn new(port: u16, token: &str, dir: &Path) -> Result<Self, Failure> {
        let headers = dir.join("grpc.headers");
        let _ = fs::remove_file(&headers);
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&headers)
            .map_err(|e| engine("cannot write the emulator's header file", e))?;
        let text = format!(
            "content-type: application/grpc\nte: trailers\nauthorization: Bearer {token}\n"
        );
        f.write_all(text.as_bytes())
            .map_err(|e| engine("cannot write the emulator's header file", e))?;
        Ok(Self { port, headers })
    }

    fn call(&self, method: &str) -> Command {
        let mut c = Command::new(CURL);
        c.args(["-s", "-N", "-X", "POST", "--http2-prior-knowledge", "-H"])
            .arg(format!("@{}", self.headers.display()))
            .arg(format!("http://127.0.0.1:{}{SERVICE}{method}", self.port));
        c
    }

    /// Opens the input stream.
    ///
    /// # Errors
    /// `engine` when curl cannot start.
    pub fn input(&self) -> Result<Input, Failure> {
        let (child, stdin) = self.open_input()?;
        Ok(Input {
            service: self.clone(),
            child,
            stdin,
        })
    }

    fn open_input(&self) -> Result<(Child, Option<ChildStdin>), Failure> {
        let mut child = self
            .call(emulator_wire::INPUT)
            .args(["-T", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| engine("cannot start curl", e))?;
        let stdin = child.stdin.take();
        Ok((child, stdin))
    }

    /// Reads frames until the emulator stops sending them or `on` says enough (returns false).
    ///
    /// # Errors
    /// `engine` when curl cannot start or the emulator sends something that is not a frame.
    pub fn frames(&self, mut on: impl FnMut(&Image<'_>) -> bool) -> Result<(), Failure> {
        let mut child = self
            .call(emulator_wire::FRAMES)
            .args(["--data-binary", "@-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| engine("cannot start curl", e))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(&proto::frame(&emulator_wire::image_format()))
                .map_err(|e| engine("cannot ask the emulator for frames", e))?;
        }
        let read = child
            .stdout
            .take()
            .map_or(Ok(()), |out| read_frames(out, &mut on));
        let _ = child.kill();
        let _ = child.wait();
        read
    }
}

fn read_frames(mut out: impl Read, on: &mut impl FnMut(&Image<'_>) -> bool) -> Result<(), Failure> {
    let mut buf: Vec<u8> = Vec::with_capacity(8 << 20);
    let mut chunk = vec![0u8; 1 << 20];
    loop {
        let n = out
            .read(&mut chunk)
            .map_err(|e| engine("cannot read the emulator's frames", e))?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(chunk.get(..n).unwrap_or_default());
        while let Some((message, used)) = proto::unframe(&buf)? {
            let image = emulator_wire::image(message)?;
            if !on(&image) {
                return Ok(());
            }
            buf.drain(..used);
        }
    }
}

/// The input stream: each event written goes to the emulator at once. The call may end while the
/// emulator keeps running (seen on a busy Mac), so a stream that ended is opened again: left
/// closed, it lost every later key and click, and `type` still answered that it had typed.
pub struct Input {
    service: Service,
    child: Child,
    stdin: Option<ChildStdin>,
}

impl Input {
    /// Sends one `InputEvent`, over a new stream when the last one ended.
    ///
    /// # Errors
    /// `engine` when a new stream does not take it either.
    pub fn send(&mut self, event: &[u8]) -> Result<(), Failure> {
        let ended = self.child.try_wait().ok().flatten().is_some();
        if !ended && self.write(event).is_ok() {
            return Ok(());
        }
        self.reopen()?;
        self.write(event)
            .map_err(|e| engine("the emulator's input stream closed", e))
    }

    fn write(&mut self, event: &[u8]) -> std::io::Result<()> {
        let stdin = self.stdin.as_mut().ok_or(ErrorKind::BrokenPipe)?;
        stdin.write_all(&proto::frame(event))?;
        stdin.flush()
    }

    fn reopen(&mut self) -> Result<(), Failure> {
        self.close();
        let status = self.child.try_wait().ok().flatten();
        let log = self.service.headers.with_file_name(LOG);
        if let Ok(mut log) = fs::OpenOptions::new().append(true).open(log) {
            let _ = writeln!(log, "input: the stream ended ({status:?}), opened again");
        }
        (self.child, self.stdin) = self.service.open_input()?;
        Ok(())
    }

    fn close(&mut self) {
        drop(self.stdin.take());
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        self.close();
    }
}
