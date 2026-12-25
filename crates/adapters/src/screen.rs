//! A session with a twin's screen over RFB (docs/CONTRACT.md T9-T16, T33, T34): connect, shake
//! hands, then a reader thread keeps the frame current from updates, asking for the next
//! incremental one each time. Commands read the held frame and send input; waiting follows the
//! updates as they come, never a timer.

use crate::clock::{left, now};
use crate::screen_reader::{Shared, State, run_reader};
use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use twin_core::code::{Code, Failure};
use twin_core::frame::Frame;
use twin_core::keys::Keymap;
use twin_core::pixels::WANTED;
use twin_core::rfb_wire::{self, ENCODINGS, Parse, Security, ServerInit};
use twin_core::url::ScreenUrl;

#[path = "screen_follow.rs"]
mod follow;
pub use follow::{Next, Waker};
#[path = "screen_input.rs"]
mod input;

/// How long connecting and the handshake may take.
const CONNECT: Duration = Duration::from_secs(4);

/// A live screen session.
pub struct Session {
    stream: TcpStream,
    keymap: Keymap,
    shared: Arc<Shared>,
    reader: Option<JoinHandle<()>>,
}

fn unreachable(url: &ScreenUrl, why: &str) -> Failure {
    Failure::new(
        Code::Unreachable,
        format!(
            "the screen at {}:{} does not answer: {why}",
            url.host(),
            url.port()
        ),
    )
}

/// Reads until `parse` has what it needs, keeping what follows in `buf`.
fn read_until<T>(
    s: &mut TcpStream,
    buf: &mut Vec<u8>,
    url: &ScreenUrl,
    parse: impl Fn(&[u8]) -> Result<Parse<T>, Failure>,
) -> Result<T, Failure> {
    loop {
        match parse(buf)? {
            Parse::Done(v, used) => {
                buf.drain(..used.min(buf.len()));
                return Ok(v);
            }
            Parse::Need(n) => {
                let have = buf.len();
                buf.resize(n.max(have + 1), 0);
                let got = s.read(buf.get_mut(have..).unwrap_or_default());
                match got {
                    Ok(0) => return Err(unreachable(url, "it closed the connection")),
                    Ok(k) => buf.truncate(have + k),
                    Err(e) => return Err(unreachable(url, &e.to_string())),
                }
            }
        }
    }
}

fn handshake(s: &mut TcpStream, url: &ScreenUrl) -> Result<(ServerInit, Vec<u8>), Failure> {
    let mut buf = Vec::with_capacity(64);
    read_until(s, &mut buf, url, rfb_wire::version)?;
    send(s, rfb_wire::VERSION, url)?;
    let security = read_until(s, &mut buf, url, rfb_wire::security)?;
    match security {
        Security::None => send(s, &[1], url)?,
        Security::Vnc => {
            send(s, &[2], url)?;
            let challenge: [u8; 16] = read_until(s, &mut buf, url, |b| {
                Ok(b.get(..16)
                    .and_then(|c| <[u8; 16]>::try_from(c).ok())
                    .map_or(Parse::Need(16), |c| Parse::Done(c, 16)))
            })?;
            let password = url.password().ok_or_else(|| {
                Failure::new(
                    Code::Auth,
                    "the screen wants a password and the URL has none",
                )
            })?;
            send(s, &rfb_wire::vnc_response(password, &challenge), url)?;
        }
    }
    read_until(s, &mut buf, url, rfb_wire::security_result).map_err(|e| {
        if e.code == Code::Unreachable {
            Failure::new(Code::Auth, format!("authentication failed: {}", e.message))
        } else {
            e
        }
    })?;
    send(s, &[1], url)?;
    let init = read_until(s, &mut buf, url, rfb_wire::server_init)?;
    Ok((init, buf))
}

fn send(s: &mut TcpStream, bytes: &[u8], url: &ScreenUrl) -> Result<(), Failure> {
    s.write_all(bytes)
        .map_err(|e| unreachable(url, &e.to_string()))
}

impl Session {
    /// Connects, shakes hands, asks for 32-bit colour and the encodings, and starts reading.
    ///
    /// # Errors
    /// `unreachable`, `auth`, or `engine` for a screen that speaks something else.
    pub fn connect(url: &ScreenUrl) -> Result<Self, Failure> {
        let addrs: Vec<_> = (url.host(), url.port())
            .to_socket_addrs()
            .map_err(|e| unreachable(url, &e.to_string()))?
            .collect();
        let mut last = unreachable(url, "no address");
        let mut stream = None;
        for a in addrs {
            match TcpStream::connect_timeout(&a, CONNECT) {
                Ok(s) => {
                    stream = Some(s);
                    break;
                }
                Err(e) => last = unreachable(url, &e.to_string()),
            }
        }
        let mut s = stream.ok_or(last)?;
        let _ = s.set_nodelay(true);
        s.set_read_timeout(Some(CONNECT))
            .map_err(|e| unreachable(url, &e.to_string()))?;
        let (init, rest) = handshake(&mut s, url)?;
        s.set_read_timeout(None)
            .map_err(|e| unreachable(url, &e.to_string()))?;
        let mut setup = rfb_wire::set_pixel_format(&WANTED);
        setup.extend(rfb_wire::set_encodings(&ENCODINGS));
        send(&mut s, &setup, url)?;
        let writer = s
            .try_clone()
            .map_err(|e| unreachable(url, &e.to_string()))?;
        let reading = s
            .try_clone()
            .map_err(|e| unreachable(url, &e.to_string()))?;
        let shared = Arc::new(Shared {
            state: Mutex::new(State::new(Frame::new(init.width, init.height))),
            changed: Condvar::new(),
            writer: Mutex::new(writer),
        });
        let for_thread = Arc::clone(&shared);
        let reader = std::thread::Builder::new()
            .name("twin-screen".into())
            .spawn(move || run_reader(reading, rest, &for_thread))
            .map_err(|e| {
                Failure::new(Code::Engine, format!("cannot start the screen reader: {e}"))
            })?;
        Ok(Self {
            stream: s,
            keymap: Keymap::for_desktop(&init.name),
            shared,
            reader: Some(reader),
        })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.shared
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// How this screen reads modifier keys.
    #[must_use]
    pub const fn keymap(&self) -> Keymap {
        self.keymap
    }

    /// Asks for the first whole frame, once: input alone never makes the screen send pixels, so
    /// a command that only types or clicks closes with nothing unread.
    fn want_frames(&self) -> Result<(), Failure> {
        let mut st = self.lock();
        if st.requested {
            return Ok(());
        }
        st.requested = true;
        let (w, h) = (st.frame.width(), st.frame.height());
        drop(st);
        self.shared.write(&rfb_wire::update_request(false, w, h))
    }

    /// Whether the connection still stands.
    #[must_use]
    pub fn alive(&self) -> bool {
        self.standing().is_ok()
    }

    /// Nothing while the connection stands.
    ///
    /// # Errors
    /// Why it ended, once it has.
    pub fn standing(&self) -> Result<(), Failure> {
        self.lock().failure.clone().map_or(Ok(()), Err)
    }

    /// The screen's size as the server last said it.
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        let st = self.lock();
        (st.frame.width(), st.frame.height())
    }

    /// Runs `f` on the held frame once a whole frame has arrived.
    ///
    /// # Errors
    /// `timeout` at `deadline`, or the connection's failure.
    pub fn with_frame<T>(
        &self,
        deadline: Instant,
        f: impl FnOnce(&Frame) -> T,
    ) -> Result<T, Failure> {
        self.want_frames()?;
        let st = self.wait_until(deadline, |st| st.ready)?;
        Ok(f(&st.frame))
    }

    /// Waits, on the screen's updates, until a whole frame makes `drawn` true.
    ///
    /// # Errors
    /// `timeout` at `deadline`, or the connection's failure.
    pub fn wait_for(
        &self,
        deadline: Instant,
        drawn: impl Fn(&Frame) -> bool,
    ) -> Result<(), Failure> {
        self.want_frames()?;
        self.wait_until(deadline, |st| st.ready && drawn(&st.frame))
            .map(drop)
    }

    /// Waits until the screen has not changed for `idle` (after its first whole frame).
    ///
    /// # Errors
    /// `timeout` when it keeps changing past `deadline`, or the connection's failure.
    pub fn wait_idle(&self, idle: Duration, deadline: Instant) -> Result<(), Failure> {
        self.wait_still(idle, deadline, |st| st.last_change)
    }

    /// Waits until `idle` has passed since the moment `since` reads from the state.
    fn wait_still(
        &self,
        idle: Duration,
        deadline: Instant,
        since: impl Fn(&State) -> Option<Instant>,
    ) -> Result<(), Failure> {
        self.want_frames()?;
        let mut st = self.wait_until(deadline, |st| st.ready)?;
        loop {
            if let Some(f) = &st.failure {
                return Err(f.clone());
            }
            let quiet = since(&st).map_or(Duration::ZERO, |t| now().saturating_duration_since(t));
            if quiet >= idle {
                return Ok(());
            }
            let rest = left(deadline);
            if rest.is_zero() {
                return Err(Failure::new(
                    Code::Timeout,
                    format!(
                        "the screen kept changing for longer than the timeout (idle {} ms)",
                        idle.as_millis()
                    ),
                ));
            }
            st = self
                .shared
                .changed
                .wait_timeout(st, (idle - quiet).min(rest))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    fn wait_until(
        &self,
        deadline: Instant,
        ok: impl Fn(&State) -> bool,
    ) -> Result<MutexGuard<'_, State>, Failure> {
        let mut st = self.lock();
        loop {
            if ok(&st) {
                return Ok(st);
            }
            if let Some(f) = &st.failure {
                return Err(f.clone());
            }
            let rest = left(deadline);
            if rest.is_zero() {
                return Err(Failure::new(
                    Code::Timeout,
                    "the screen sent no whole frame in time",
                ));
            }
            st = self
                .shared
                .changed
                .wait_timeout(st, rest)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }
}

/// How long a closing session that asked for frames waits for the screen to hang up, so input
/// sent with frames in flight is read before the connection goes.
const LINGER: Duration = Duration::from_millis(150);

impl Drop for Session {
    /// Closes gracefully: the write side first, so everything sent is delivered, then waits for
    /// the screen to hang up. Closing with unread pixels in the socket would send a reset, and a
    /// reset can lose the last input sent before it.
    fn drop(&mut self) {
        let _ = self.stream.shutdown(Shutdown::Write);
        if self.lock().requested {
            drop(self.wait_until(now() + LINGER, |st| st.failure.is_some()));
        }
        let _ = self.stream.shutdown(Shutdown::Both);
        if let Some(r) = self.reader.take() {
            let _ = r.join();
        }
    }
}
