//! The server's side of the screen protocol, for a screen twin serves itself (docs/CONTRACT.md
//! T60): the handshake with VNC authentication (the password in the twin's screen URL) and the
//! client's messages, read as a streaming state machine (split anywhere, they read the same). It
//! serves twin's own client, which speaks 3.8, and others: macOS's Screen Sharing (T67) says 3.3 to
//! any server that is not a Mac. What the server sends is `rfb_update`'s.

use crate::code::{Code, Failure};
use crate::pixels::PixelFormat;
use crate::rfb_wire::{Parse, VERSION};

/// What the server says first.
pub const GREETING: &[u8; 12] = VERSION;

/// Security's result: it passed.
pub const SECURITY_OK: [u8; 4] = [0; 4];

/// The protocol a client speaks; they differ in the handshake alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Version {
    /// 3.3, and any version unknown to the protocol: the server picks the security type.
    V33,
    /// 3.7: the client picks it, and a refusal has no reason.
    V37,
    /// 3.8 or later.
    #[default]
    V38,
}

impl Version {
    /// The version `v` says, its 12 bytes; none when it is not RFB 3.
    fn of(v: &[u8]) -> Option<Self> {
        let minor = v.strip_prefix(b"RFB 003.")?.get(..3)?;
        Some(
            match std::str::from_utf8(minor).ok()?.parse::<u16>().ok()? {
                8.. => Self::V38,
                7 => Self::V37,
                _ => Self::V33,
            },
        )
    }

    /// What answers the version: VNC authentication, the one security type there is, offered to
    /// a client that picks and told to one that does not, whose challenge comes at once.
    #[must_use]
    pub fn security(self) -> &'static [u8] {
        match self {
            Self::V33 => &[0, 0, 0, 2],
            Self::V37 | Self::V38 => &[1, 2],
        }
    }

    /// Security's result: the password was wrong, and why where the version has room for it.
    #[must_use]
    pub fn refused(self) -> Vec<u8> {
        let mut m = vec![0, 0, 0, 1];
        if self == Self::V38 {
            m.extend_from_slice(&[0, 0, 0, 14]);
            m.extend_from_slice(b"wrong password");
        }
        m
    }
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
    /// Its version: answer with `Version::security`, and at `Version::V33` with the challenge too.
    Version(Version),
    /// Its security type: answer with a 16-byte challenge.
    Security,
    /// Its answer to the challenge: compare with `rfb_wire::vnc_response`, then answer with
    /// `SECURITY_OK` or `Version::refused`.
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
    /// `engine` for a client that does not speak RFB 3, picks another security type or sends an
    /// unknown message.
    pub fn next(&mut self, b: &[u8]) -> Result<Parse<Incoming>, Failure> {
        let parsed = match self.phase {
            Phase::Version => need_or(12, b, || b.get(..12)).map_ok(|v| {
                Version::of(v)
                    .map(Incoming::Version)
                    .ok_or_else(|| bad(format!("version {:?}", String::from_utf8_lossy(v))))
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
                (Phase::Version, Incoming::Version(Version::V33)) | (Phase::Security, _) => {
                    Phase::Auth
                }
                (Phase::Version, _) => Phase::Security,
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

#[cfg(test)]
#[path = "rfb_server_tests.rs"]
mod tests;
