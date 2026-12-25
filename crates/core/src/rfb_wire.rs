//! The RFB 3.8 handshake and the client's messages (docs/CONTRACT.md T33), sans I/O: each parser
//! reads from the bytes received so far and says either how many it needs in all, or what it
//! read and how many bytes that took.

use crate::code::{Code, Failure};
use crate::pixels::PixelFormat;
use des::Des;
use des::cipher::{BlockCipherEncrypt, KeyInit};

/// Raw pixels.
pub const ENC_RAW: i32 = 0;
/// The cursor's shape: the framework's own screen stops the VM when a client does not say it.
pub const ENC_CURSOR: i32 = -239;
/// A new desktop size.
pub const ENC_DESKTOP_SIZE: i32 = -223;
/// A new desktop size with its screens.
pub const ENC_EXT_DESKTOP_SIZE: i32 = -308;
/// What the client announces, always all of them.
pub const ENCODINGS: [i32; 4] = [ENC_RAW, ENC_CURSOR, ENC_DESKTOP_SIZE, ENC_EXT_DESKTOP_SIZE];

/// The client's version string.
pub const VERSION: &[u8; 12] = b"RFB 003.008\n";

/// What a parser made of the bytes so far.
#[derive(Debug, PartialEq, Eq)]
pub enum Parse<T> {
    /// It needs this many bytes in all, counted from the start.
    Need(usize),
    /// It read a value, taking this many bytes.
    Done(T, usize),
}

/// A security type the server offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Security {
    /// No authentication.
    None,
    /// VNC authentication: DES of a challenge.
    Vnc,
}

/// The server's first message after the handshake.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerInit {
    /// The screen's width.
    pub width: u32,
    /// The screen's height.
    pub height: u32,
    /// The server's own pixel format.
    pub format: PixelFormat,
    /// The desktop's name.
    pub name: String,
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    let s: [u8; 4] = b.get(at..at + 4)?.try_into().ok()?;
    Some(u32::from_be_bytes(s))
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    let s: [u8; 2] = b.get(at..at + 2)?.try_into().ok()?;
    Some(u16::from_be_bytes(s))
}

fn len(n: u32) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}

/// The server's version: it must speak 3.8 or later.
///
/// # Errors
/// `engine` for a server that is not RFB or older than 3.8.
pub fn version(b: &[u8]) -> Result<Parse<()>, Failure> {
    let Some(head) = b.get(..12) else {
        return Ok(Parse::Need(12));
    };
    let text = String::from_utf8_lossy(head);
    let ok = text.starts_with("RFB ") && text.get(4..11).is_some_and(|v| v >= "003.008");
    if ok {
        Ok(Parse::Done((), 12))
    } else {
        Err(Failure::new(
            Code::Engine,
            format!("not an RFB 3.8 screen: {:?}", text.trim_end()),
        ))
    }
}

/// The security types offered; the one the client picks.
///
/// # Errors
/// `engine` with the server's reason when it offers none, or none the client speaks.
pub fn security(b: &[u8]) -> Result<Parse<Security>, Failure> {
    let Some(&n) = b.first() else {
        return Ok(Parse::Need(1));
    };
    if n == 0 {
        return match reason(b, 1) {
            Parse::Need(k) => Ok(Parse::Need(k)),
            Parse::Done(why, _) => Err(Failure::new(
                Code::Engine,
                format!("the screen refused the connection: {why}"),
            )),
        };
    }
    let end = 1 + usize::from(n);
    let Some(types) = b.get(1..end) else {
        return Ok(Parse::Need(end));
    };
    if types.contains(&1) {
        Ok(Parse::Done(Security::None, end))
    } else if types.contains(&2) {
        Ok(Parse::Done(Security::Vnc, end))
    } else {
        Err(Failure::new(
            Code::Engine,
            format!("the screen offers only security types {types:?}"),
        ))
    }
}

/// The longest text of the handshake that is waited for, a desktop's name or a reason, far past an
/// honest one. A server could announce 4 GB and have them set aside for it.
const MAX_TEXT: u32 = 64 * 1024;

/// A reason string: a length, then the text.
fn reason(b: &[u8], at: usize) -> Parse<String> {
    let Some(n) = u32_at(b, at) else {
        return Parse::Need(at + 4);
    };
    if n > MAX_TEXT {
        return Parse::Done(format!("its reason is {n} bytes long"), at + 4);
    }
    let end = at + 4 + len(n);
    match b.get(at + 4..end) {
        Some(text) => Parse::Done(String::from_utf8_lossy(text).into_owned(), end),
        None => Parse::Need(end),
    }
}

/// The result of authentication.
///
/// # Errors
/// `auth` with the server's reason when it failed.
pub fn security_result(b: &[u8]) -> Result<Parse<()>, Failure> {
    let Some(status) = u32_at(b, 0) else {
        return Ok(Parse::Need(4));
    };
    if status == 0 {
        return Ok(Parse::Done((), 4));
    }
    match reason(b, 4) {
        Parse::Need(n) => Ok(Parse::Need(n)),
        Parse::Done(why, _) => Err(Failure::new(
            Code::Auth,
            format!("the screen refused the password: {why}"),
        )),
    }
}

/// The widest and tallest a desktop, or a picture on it, may be: twice an 8K screen. A server
/// could announce 65535 each way and have 17 GB set aside for it.
pub const MAX_SIDE: u32 = 16384;

/// Nothing for a size within [`MAX_SIDE`].
///
/// # Errors
/// `engine` for a larger one.
pub fn check_size(w: u32, h: u32) -> Result<(), Failure> {
    if w <= MAX_SIDE && h <= MAX_SIDE {
        return Ok(());
    }
    Err(Failure::new(
        Code::Engine,
        format!("the screen says it is {w}x{h}; twin takes {MAX_SIDE} each way at most"),
    ))
}

/// The server's init message.
///
/// # Errors
/// `engine` for a desktop larger than [`MAX_SIDE`], or a name longer than any.
pub fn server_init(b: &[u8]) -> Result<Parse<ServerInit>, Failure> {
    let (Some(w), Some(h), Some(n)) = (u16_at(b, 0), u16_at(b, 2), u32_at(b, 20)) else {
        return Ok(Parse::Need(24));
    };
    check_size(u32::from(w), u32::from(h))?;
    if n > MAX_TEXT {
        return Err(Failure::new(
            Code::Engine,
            format!("the screen's name is {n} bytes long; twin takes {MAX_TEXT} at most"),
        ));
    }
    let end = 24 + len(n);
    let (Some(pf), Some(name)) = (b.get(4..20), b.get(24..end)) else {
        return Ok(Parse::Need(end));
    };
    let mut raw = [0u8; 16];
    raw.copy_from_slice(pf);
    Ok(Parse::Done(
        ServerInit {
            width: u32::from(w),
            height: u32::from(h),
            format: PixelFormat::from_bytes(&raw),
            name: String::from_utf8_lossy(name).into_owned(),
        },
        end,
    ))
}

/// The answer to a VNC challenge: DES of it, keyed by the password's first eight bytes with the
/// bits of each byte reversed.
#[must_use]
pub fn vnc_response(password: &str, challenge: &[u8; 16]) -> [u8; 16] {
    let mut key = [0u8; 8];
    for (k, p) in key.iter_mut().zip(password.bytes()) {
        *k = p.reverse_bits();
    }
    let cipher = Des::new(&key.into());
    let mut out = *challenge;
    for half in out.as_chunks_mut::<8>().0 {
        let mut block = (*half).into();
        cipher.encrypt_block(&mut block);
        half.copy_from_slice(&block);
    }
    out
}

/// SetPixelFormat.
#[must_use]
pub fn set_pixel_format(pf: &PixelFormat) -> Vec<u8> {
    let mut m = vec![0, 0, 0, 0];
    m.extend_from_slice(&pf.to_bytes());
    m
}

/// SetEncodings.
#[must_use]
pub fn set_encodings(list: &[i32]) -> Vec<u8> {
    let mut m = vec![2, 0];
    m.extend_from_slice(&u16::try_from(list.len()).unwrap_or(u16::MAX).to_be_bytes());
    for e in list {
        m.extend_from_slice(&e.to_be_bytes());
    }
    m
}

/// FramebufferUpdateRequest of the whole screen.
#[must_use]
pub fn update_request(incremental: bool, width: u32, height: u32) -> Vec<u8> {
    let mut m = vec![3, u8::from(incremental), 0, 0, 0, 0];
    m.extend_from_slice(&u16::try_from(width).unwrap_or(u16::MAX).to_be_bytes());
    m.extend_from_slice(&u16::try_from(height).unwrap_or(u16::MAX).to_be_bytes());
    m
}

/// KeyEvent.
#[must_use]
pub fn key_event(down: bool, sym: u32) -> [u8; 8] {
    let [a, b, c, d] = sym.to_be_bytes();
    [4, u8::from(down), 0, 0, a, b, c, d]
}

/// PointerEvent.
#[must_use]
pub fn pointer_event(mask: u8, x: u16, y: u16) -> [u8; 6] {
    let [x0, x1] = x.to_be_bytes();
    let [y0, y1] = y.to_be_bytes();
    [5, mask, x0, x1, y0, y1]
}

#[cfg(test)]
#[path = "rfb_wire_tests.rs"]
mod tests;
