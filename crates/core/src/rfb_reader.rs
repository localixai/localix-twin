//! The server's messages, read as a stream (docs/CONTRACT.md T33, T34), sans I/O. `next` reads
//! one event from the bytes held so far or says how many it needs in all, so a large frame is
//! parsed once, when its bytes are all there, never re-read as they arrive.

use crate::code::{Code, Failure};
use crate::rfb_wire::{
    ENC_CURSOR, ENC_DESKTOP_SIZE, ENC_EXT_DESKTOP_SIZE, ENC_RAW, Parse, check_size,
};

/// One thing the server said.
#[derive(Debug, PartialEq, Eq)]
pub enum Event<'a> {
    /// A FramebufferUpdate begins with this many rectangles.
    UpdateStart,
    /// Raw pixels for a rectangle, in the client's pixel format.
    Raw {
        /// Left edge.
        x: u32,
        /// Top edge.
        y: u32,
        /// Width.
        w: u32,
        /// Height.
        h: u32,
        /// `w * h` pixels.
        data: &'a [u8],
    },
    /// The cursor's shape (not part of the screen's pixels).
    Cursor,
    /// The desktop has a new size.
    DesktopSize {
        /// The new width.
        width: u32,
        /// The new height.
        height: u32,
    },
    /// The update is over.
    UpdateEnd,
    /// A bell, a colour map, a piece of a cut text or the end of continuous updates: nothing for
    /// the frame.
    Other,
}

/// Where the reader is between messages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reader {
    rects_left: Option<u16>,
    /// Bytes of a cut text still to come. How many is the server's word, up to 4 GB, and nobody
    /// here reads them: they are let go as they come, never awaited whole.
    cut_left: usize,
}

fn u16_at(b: &[u8], at: usize) -> Option<u32> {
    let s: [u8; 2] = b.get(at..at + 2)?.try_into().ok()?;
    Some(u32::from(u16::from_be_bytes(s)))
}

fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    let s: [u8; 4] = b.get(at..at + 4)?.try_into().ok()?;
    usize::try_from(u32::from_be_bytes(s)).ok()
}

fn size(n: u32) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}

impl Reader {
    /// The next event in `b`, pixels being `bytes_per_pixel` bytes each.
    ///
    /// # Errors
    /// `engine` for a message or an encoding the client never asked for.
    pub fn next<'a>(
        &mut self,
        b: &'a [u8],
        bytes_per_pixel: usize,
    ) -> Result<Parse<Event<'a>>, Failure> {
        if self.cut_left > 0 {
            let n = self.cut_left.min(b.len());
            self.cut_left -= n;
            return Ok(if n == 0 {
                Parse::Need(1)
            } else {
                Parse::Done(Event::Other, n)
            });
        }
        match self.rects_left {
            Some(0) => {
                self.rects_left = None;
                Ok(Parse::Done(Event::UpdateEnd, 0))
            }
            Some(left) => {
                let parsed = rect(b, bytes_per_pixel)?;
                if matches!(parsed, Parse::Done(..)) {
                    self.rects_left = Some(left - 1);
                }
                Ok(parsed)
            }
            None => self.message(b),
        }
    }

    fn message<'a>(&mut self, b: &'a [u8]) -> Result<Parse<Event<'a>>, Failure> {
        let Some(&kind) = b.first() else {
            return Ok(Parse::Need(1));
        };
        match kind {
            0 => match u16_at(b, 2) {
                Some(n) => {
                    self.rects_left = Some(u16::try_from(n).unwrap_or(u16::MAX));
                    Ok(Parse::Done(Event::UpdateStart, 4))
                }
                None => Ok(Parse::Need(4)),
            },
            1 => Ok(match u16_at(b, 4) {
                Some(n) => sized(b, 6 + size(n) * 6, Event::Other),
                None => Parse::Need(6),
            }),
            2 | 150 => Ok(Parse::Done(Event::Other, 1)),
            3 => Ok(match u32_at(b, 4) {
                Some(n) => {
                    self.cut_left = n;
                    Parse::Done(Event::Other, 8)
                }
                None => Parse::Need(8),
            }),
            other => Err(Failure::new(
                Code::Engine,
                format!("the screen sent an unknown message {other}"),
            )),
        }
    }
}

/// `event` once `b` holds `end` bytes.
fn sized<'a>(b: &[u8], end: usize, event: Event<'a>) -> Parse<Event<'a>> {
    if b.len() >= end {
        Parse::Done(event, end)
    } else {
        Parse::Need(end)
    }
}

/// One rectangle of an update.
fn rect(b: &[u8], bpp: usize) -> Result<Parse<Event<'_>>, Failure> {
    let (Some(x), Some(y), Some(w), Some(h)) =
        (u16_at(b, 0), u16_at(b, 2), u16_at(b, 4), u16_at(b, 6))
    else {
        return Ok(Parse::Need(12));
    };
    let Some(enc) = b
        .get(8..12)
        .and_then(|s| <[u8; 4]>::try_from(s).ok())
        .map(i32::from_be_bytes)
    else {
        return Ok(Parse::Need(12));
    };
    check_size(w, h)?;
    let pixels = size(w) * size(h) * bpp;
    match enc {
        ENC_RAW => Ok(match b.get(12..12 + pixels) {
            Some(data) => Parse::Done(Event::Raw { x, y, w, h, data }, 12 + pixels),
            None => Parse::Need(12 + pixels),
        }),
        ENC_CURSOR => Ok(sized(
            b,
            12 + pixels + size(w).div_ceil(8) * size(h),
            Event::Cursor,
        )),
        ENC_DESKTOP_SIZE => Ok(Parse::Done(
            Event::DesktopSize {
                width: w,
                height: h,
            },
            12,
        )),
        ENC_EXT_DESKTOP_SIZE => Ok(match b.get(12) {
            Some(&screens) => sized(
                b,
                16 + 16 * usize::from(screens),
                Event::DesktopSize {
                    width: w,
                    height: h,
                },
            ),
            None => Parse::Need(13),
        }),
        other => Err(Failure::new(
            Code::Engine,
            format!("the screen sent encoding {other}, never asked for"),
        )),
    }
}

#[cfg(test)]
#[path = "rfb_reader_tests.rs"]
mod tests;
