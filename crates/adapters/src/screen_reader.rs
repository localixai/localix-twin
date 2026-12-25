//! The reader thread of a screen session (docs/CONTRACT.md T34): it reads the server's messages
//! with the core's streaming reader, applies Raw rectangles to the held frame, follows desktop
//! size changes, marks when the picture last changed, wakes whoever waits, and asks for the next
//! update after each one, incremental once a whole frame is held.

use crate::clock::now;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Instant;
use twin_core::code::{Code, Failure};
use twin_core::flicker::Flicker;
use twin_core::frame::Frame;
use twin_core::pixels::BYTES;
use twin_core::rfb_reader::{Event, Reader};
use twin_core::rfb_wire::{self, Parse};

/// Bytes asked of the socket at least per read.
const CHUNK: usize = 256 * 1024;

/// What the reader and the commands share.
pub struct Shared {
    /// The frame and what is known of it.
    pub state: Mutex<State>,
    /// Signalled after every update and when the connection fails.
    pub changed: Condvar,
    /// The one writer of the connection, so messages never interleave.
    pub writer: Mutex<TcpStream>,
}

impl Shared {
    /// Writes one or more client messages.
    ///
    /// # Errors
    /// `unreachable` when the connection is gone.
    pub fn write(&self, bytes: &[u8]) -> Result<(), Failure> {
        let mut w = self.writer.lock().unwrap_or_else(PoisonError::into_inner);
        w.write_all(bytes).and_then(|()| w.flush()).map_err(|e| {
            Failure::new(
                Code::Unreachable,
                format!("the screen connection broke: {e}"),
            )
        })
    }
}

/// The held frame and its news.
pub struct State {
    /// The pixels.
    pub frame: Frame,
    /// A whole frame has arrived since the last size change.
    pub ready: bool,
    /// When pixels last changed.
    pub last_change: Option<Instant>,
    /// When input was last sent.
    pub last_input: Option<Instant>,
    /// Why the connection ended, once it did.
    pub failure: Option<Failure>,
    /// Frames were asked for.
    pub requested: bool,
    /// What recent updates showed, so a blinking caret does not count as change.
    pub flicker: Flicker,
    /// Updates that drew pixels or resized the screen, counted, so a recorder takes each picture
    /// once, flicker included.
    pub drawn: u64,
    /// Wakes asked for by a [`crate::screen::Waker`], counted, so a waiting recorder hears them.
    pub nudges: u64,
}

impl State {
    /// A state waiting for its first frame.
    #[must_use]
    pub const fn new(frame: Frame) -> Self {
        Self {
            frame,
            ready: false,
            last_change: None,
            last_input: None,
            failure: None,
            requested: false,
            flicker: Flicker::new(),
            drawn: 0,
            nudges: 0,
        }
    }
}

/// Reads until the connection ends; `buf` holds bytes already received after the handshake.
pub fn run_reader(mut stream: TcpStream, buf: Vec<u8>, shared: &Shared) {
    let failure = read_loop(&mut stream, Inbox::new(buf), shared);
    let mut st = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
    st.failure = Some(failure);
    drop(st);
    shared.changed.notify_all();
}

/// What one update brought.
#[derive(Default)]
struct Update {
    changed: bool,
    resized: bool,
    drew: bool,
}

/// Bytes received and not yet read as messages, in a buffer that keeps its length: only what it
/// grows by is ever cleared. A whole screen comes in tens of reads, and clearing all that was
/// still missing before each one cost more than the picture itself on a slow link.
struct Inbox {
    buf: Vec<u8>,
    filled: usize,
}

impl Inbox {
    const fn new(buf: Vec<u8>) -> Self {
        let filled = buf.len();
        Self { buf, filled }
    }

    /// The bytes received from `pos` on.
    fn from(&self, pos: usize) -> &[u8] {
        self.buf.get(pos..self.filled).unwrap_or_default()
    }

    /// Drops the first `n` bytes received.
    fn consume(&mut self, n: usize) {
        let n = n.min(self.filled);
        self.buf.copy_within(n..self.filled, 0);
        self.filled -= n;
    }

    /// Reads once, with room for `need` bytes in all and a chunk at least; how many came.
    fn fill(&mut self, stream: &mut impl Read, need: usize) -> std::io::Result<usize> {
        let want = need.max(self.filled + CHUNK);
        if self.buf.len() < want {
            self.buf.resize(want, 0);
        }
        let got = stream.read(self.buf.get_mut(self.filled..).unwrap_or_default())?;
        self.filled += got;
        Ok(got)
    }
}

fn read_loop(stream: &mut TcpStream, mut inbox: Inbox, shared: &Shared) -> Failure {
    let mut reader = Reader::default();
    let mut update = Update::default();
    loop {
        let mut pos = 0;
        let need = loop {
            match reader.next(inbox.from(pos), BYTES) {
                Err(f) => return f,
                Ok(Parse::Need(n)) => break n,
                Ok(Parse::Done(event, used)) => {
                    if let Err(f) = handle(event, &mut update, shared) {
                        return f;
                    }
                    pos += used;
                }
            }
        };
        inbox.consume(pos);
        match inbox.fill(stream, need) {
            Ok(0) => return Failure::new(Code::Unreachable, "the screen closed the connection"),
            Ok(_) => {}
            Err(e) => {
                return Failure::new(
                    Code::Unreachable,
                    format!("the screen connection broke: {e}"),
                );
            }
        }
    }
}

fn handle(event: Event<'_>, update: &mut Update, shared: &Shared) -> Result<(), Failure> {
    match event {
        Event::UpdateStart => *update = Update::default(),
        Event::Raw { x, y, w, h, data } => {
            let mut st = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
            st.frame.apply_raw(x, y, w, h, data)?;
            update.drew = true;
            update.changed |= st.flicker.is_new((x, y, w, h), data);
        }
        Event::DesktopSize { width, height } => {
            let mut st = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
            // QEMU's server says the size in every answer to a full request, changed or not: the
            // same size again is no resize, or every wait would start over (T16).
            if (st.frame.width(), st.frame.height()) == (width, height) {
                return Ok(());
            }
            st.frame.resize(width, height);
            st.flicker.clear();
            st.ready = false;
            update.resized = true;
        }
        Event::UpdateEnd => {
            let mut st = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
            if update.changed || update.resized {
                st.last_change = Some(now());
            }
            if update.drew || update.resized {
                st.drawn += 1;
            }
            if st.frame.complete() {
                st.ready = true;
            }
            let full = !st.ready;
            let (w, h) = (st.frame.width(), st.frame.height());
            if full {
                st.frame.reset_coverage();
            }
            drop(st);
            shared.changed.notify_all();
            // A closing session has shut its write side: the read side still drains to the end,
            // and a connection that truly broke ends the read loop by itself.
            let _ = shared.write(&rfb_wire::update_request(!full, w, h));
        }
        Event::Cursor | Event::Other => {}
    }
    Ok(())
}

#[cfg(test)]
#[path = "screen_reader_tests.rs"]
mod tests;
