//! The server's side of the screen protocol, for a screen twin serves itself (docs/CONTRACT.md
//! T60): the handshake with VNC authentication (the password in the twin's screen URL), the
//! client's messages read as a streaming state
//! machine (split anywhere, they read the same), and the server's messages written. It serves
//! twin's own client, which always asks for `pixels::WANTED`; frames are sent in that format.

use crate::code::{Code, Failure};
use crate::pixels::{BYTES, PixelFormat, WANTED};
use crate::rfb_wire::{ENC_DESKTOP_SIZE, ENC_RAW, Parse, VERSION};

/// What the server says first.
pub const GREETING: &[u8; 12] = VERSION;

/// The security types offered after the version: one, VNC authentication.
pub const SECURITY: [u8; 2] = [1, 2];

/// Security's result: it passed.
pub const SECURITY_OK: [u8; 4] = [0; 4];

/// Security's result: the password was wrong, and why.
#[must_use]
pub fn security_failed() -> Vec<u8> {
    let why = b"wrong password";
    let mut m = vec![0, 0, 0, 1, 0, 0, 0, 14];
    m.extend_from_slice(why);
    m
}

/// Where the handshake is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    /// The client's version is next.
    #[default]
    Version,
    /// Its pick of security type.
    Security,
    /// Its answer to the challenge.
    Auth,
    /// Its init message.
    Init,
    /// Its normal messages.
    Messages,
}

/// What the client said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Incoming {
    /// Its version: answer with `SECURITY`.
    Version,
    /// Its security type: answer with a 16-byte challenge.
    Security,
    /// Its answer to the challenge: compare with `rfb_wire::vnc_response`, then answer with
    /// `SECURITY_OK` or `security_failed`.
    Response([u8; 16]),
    /// Its init: answer with `server_init`.
    Init,
    /// The pixel format it wants.
    PixelFormat(PixelFormat),
    /// The encodings it reads.
    Encodings(Vec<i32>),
    /// It wants an update; `incremental` when only changes are.
    Update {
        /// Only what changed.
        incremental: bool,
    },
    /// A key went down or up.
    Key {
        /// Down.
        down: bool,
        /// Its X11 keysym.
        sym: u32,
    },
    /// The pointer.
    Pointer {
        /// The buttons held.
        mask: u8,
        /// Where.
        x: u16,
        /// Where.
        y: u16,
    },
    /// Its clipboard, which twin's screens do not take.
    Cut,
}

/// The client's messages read in order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reader {
    phase: Phase,
}

fn bad(what: String) -> Failure {
    Failure::new(Code::Engine, format!("the screen client sent {what}"))
}

fn be16(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn need_or<T>(n: usize, b: &[u8], f: impl FnOnce() -> Option<T>) -> Parse<T> {
    match (b.len() >= n).then(f).flatten() {
        Some(v) => Parse::Done(v, n),
        None => Parse::Need(n),
    }
}

impl Reader {
    /// A reader at the start of a connection.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The next message in `b`, or how many bytes it needs.
    ///
    /// # Errors
    /// `engine` for a client that is not RFB 3.8, picks another security type or sends an
    /// unknown message.
    pub fn next(&mut self, b: &[u8]) -> Result<Parse<Incoming>, Failure> {
        let parsed = match self.phase {
            Phase::Version => need_or(12, b, || b.get(..12)).map_ok(|v| {
                if v.starts_with(b"RFB 003.") && v.get(8..11) >= Some(&b"008"[..]) {
                    Ok(Incoming::Version)
                } else {
                    Err(bad(format!("version {:?}", String::from_utf8_lossy(v))))
                }
            })?,
            Phase::Security => need_or(1, b, || b.first().copied()).map_ok(|t| match t {
                2 => Ok(Incoming::Security),
                other => Err(bad(format!("security type {other}"))),
            })?,
            Phase::Auth => need_or(16, b, || {
                let mut r = [0u8; 16];
                r.copy_from_slice(b.get(..16)?);
                Some(Incoming::Response(r))
            }),
            Phase::Init => need_or(1, b, || Some(Incoming::Init)),
            Phase::Messages => message(b)?,
        };
        if let Parse::Done(ref m, _) = parsed {
            self.phase = match (self.phase, m) {
                (Phase::Version, _) => Phase::Security,
                (Phase::Security, _) => Phase::Auth,
                (Phase::Auth, _) => Phase::Init,
                (Phase::Init | Phase::Messages, _) => Phase::Messages,
            };
        }
        Ok(parsed)
    }
}

trait MapOk<T> {
    fn map_ok<U>(self, f: impl FnOnce(T) -> Result<U, Failure>) -> Result<Parse<U>, Failure>;
}

impl<T> MapOk<T> for Parse<T> {
    fn map_ok<U>(self, f: impl FnOnce(T) -> Result<U, Failure>) -> Result<Parse<U>, Failure> {
        Ok(match self {
            Self::Need(n) => Parse::Need(n),
            Self::Done(v, n) => Parse::Done(f(v)?, n),
        })
    }
}

fn message(b: &[u8]) -> Result<Parse<Incoming>, Failure> {
    let Some(&kind) = b.first() else {
        return Ok(Parse::Need(1));
    };
    Ok(match kind {
        0 => need_or(20, b, || {
            let mut raw = [0u8; 16];
            raw.copy_from_slice(b.get(4..20)?);
            Some(Incoming::PixelFormat(PixelFormat::from_bytes(&raw)))
        }),
        2 => {
            let Some(n) = be16(b, 2) else {
                return Ok(Parse::Need(4));
            };
            let end = 4 + 4 * usize::from(n);
            need_or(end, b, || {
                let list = (0..usize::from(n))
                    .filter_map(|i| be32(b, 4 + 4 * i).map(u32::cast_signed))
                    .collect();
                Some(Incoming::Encodings(list))
            })
        }
        3 => need_or(10, b, || {
            Some(Incoming::Update {
                incremental: *b.get(1)? != 0,
            })
        }),
        4 => need_or(8, b, || {
            Some(Incoming::Key {
                down: *b.get(1)? != 0,
                sym: be32(b, 4)?,
            })
        }),
        5 => need_or(6, b, || {
            Some(Incoming::Pointer {
                mask: *b.get(1)?,
                x: be16(b, 2)?,
                y: be16(b, 4)?,
            })
        }),
        6 => {
            let Some(n) = be32(b, 4) else {
                return Ok(Parse::Need(8));
            };
            let end = usize::try_from(n).map_or(usize::MAX, |n| n.saturating_add(8));
            need_or(end, b, || Some(Incoming::Cut))
        }
        other => return Err(bad(format!("message type {other}"))),
    })
}

/// The server's init: the screen's size, `WANTED` as its format, its name.
#[must_use]
pub fn server_init(width: u16, height: u16, name: &str) -> Vec<u8> {
    let mut m = Vec::with_capacity(24 + name.len());
    m.extend_from_slice(&width.to_be_bytes());
    m.extend_from_slice(&height.to_be_bytes());
    m.extend_from_slice(&WANTED.to_bytes());
    m.extend_from_slice(&u32::try_from(name.len()).unwrap_or(0).to_be_bytes());
    m.extend_from_slice(name.as_bytes());
    m
}

/// A rectangle of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    /// Left.
    pub x: u16,
    /// Top.
    pub y: u16,
    /// Width.
    pub w: u16,
    /// Height.
    pub h: u16,
}

fn rect_head(m: &mut Vec<u8>, r: Rect, encoding: i32) {
    for v in [r.x, r.y, r.w, r.h] {
        m.extend_from_slice(&v.to_be_bytes());
    }
    m.extend_from_slice(&encoding.to_be_bytes());
}

/// A framebuffer update of `rects` taken from `pixels`, a `width`-wide screen in `WANTED`'s
/// format; rectangles reaching outside it are cut to it.
#[must_use]
pub fn update(pixels: &[u8], width: u16, rects: &[Rect]) -> Vec<u8> {
    let stride = usize::from(width) * BYTES;
    let bytes: usize = rects
        .iter()
        .map(|r| 12 + usize::from(r.w) * usize::from(r.h) * BYTES)
        .sum();
    let mut m = Vec::with_capacity(4 + bytes);
    m.extend_from_slice(&[0, 0]);
    m.extend_from_slice(&u16::try_from(rects.len()).unwrap_or(u16::MAX).to_be_bytes());
    for r in rects {
        rect_head(&mut m, *r, ENC_RAW);
        let row = usize::from(r.w) * BYTES;
        for y in usize::from(r.y)..usize::from(r.y) + usize::from(r.h) {
            let at = y * stride + usize::from(r.x) * BYTES;
            match pixels.get(at..at + row) {
                Some(px) => m.extend_from_slice(px),
                None => m.resize(m.len() + row, 0),
            }
        }
    }
    m
}

/// An update saying the screen is now `width` by `height`.
#[must_use]
pub fn resize(width: u16, height: u16) -> Vec<u8> {
    let mut m = vec![0, 0, 0, 1];
    rect_head(
        &mut m,
        Rect {
            x: 0,
            y: 0,
            w: width,
            h: height,
        },
        ENC_DESKTOP_SIZE,
    );
    m
}

#[cfg(test)]
#[path = "rfb_server_tests.rs"]
mod tests;
