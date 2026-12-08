//! The little of Protocol Buffers and gRPC's framing that the Android emulator's control service
//! needs (docs/CONTRACT.md T60): messages written field by field, read into their fields, and the
//! five-byte frame gRPC puts around each message. No schema compiler: the emulator's messages are
//! few and small, and each is written beside the rule that uses it (`emulator_wire`).

use crate::code::{Code, Failure};

/// A message being written, field by field.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Writer {
    bytes: Vec<u8>,
}

fn varint(out: &mut Vec<u8>, mut v: u64) {
    let [low, ..] = v.to_le_bytes();
    if v < 0x80 {
        out.push(low);
        return;
    }
    out.push(low | 0x80);
    v >>= 7;
    varint(out, v);
}

impl Writer {
    /// An empty message.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A varint field (`int32`, `uint32`, `uint64`, an enum); zero is the default and not written.
    #[must_use]
    pub fn uint(mut self, field: u32, v: u64) -> Self {
        if v != 0 {
            varint(&mut self.bytes, u64::from(field) << 3);
            varint(&mut self.bytes, v);
        }
        self
    }

    /// An `int32` field, negative values as ten-byte varints as the format says.
    #[must_use]
    pub fn int(self, field: u32, v: i32) -> Self {
        self.uint(field, i64::from(v).cast_unsigned())
    }

    /// A length-delimited field: bytes, a string or a message.
    #[must_use]
    pub fn bytes(mut self, field: u32, v: &[u8]) -> Self {
        varint(&mut self.bytes, (u64::from(field) << 3) | 2);
        varint(&mut self.bytes, v.len() as u64);
        self.bytes.extend_from_slice(v);
        self
    }

    /// An embedded message.
    #[must_use]
    pub fn message(self, field: u32, m: &Self) -> Self {
        self.bytes(field, &m.bytes)
    }

    /// The message's bytes.
    #[must_use]
    pub fn finish(self) -> Vec<u8> {
        self.bytes
    }
}

/// One field read from a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field<'a> {
    /// A varint.
    Uint(u32, u64),
    /// A length-delimited field.
    Bytes(u32, &'a [u8]),
    /// A fixed 64- or 32-bit field, skipped.
    Fixed(u32),
}

fn bad(what: &str) -> Failure {
    Failure::new(Code::Engine, format!("the emulator sent {what}"))
}

fn read_varint(b: &[u8], at: &mut usize) -> Result<u64, Failure> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let byte = *b.get(*at).ok_or_else(|| bad("a cut varint"))?;
        *at += 1;
        v |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return Ok(v);
        }
    }
    Err(bad("a varint over ten bytes"))
}

/// The fields of a message in order.
///
/// # Errors
/// `engine` for bytes that are not a message.
pub fn fields(b: &[u8]) -> Result<Vec<Field<'_>>, Failure> {
    let mut at = 0;
    let mut out = Vec::new();
    while at < b.len() {
        let key = read_varint(b, &mut at)?;
        let field = u32::try_from(key >> 3).map_err(|e| bad(&format!("a field number: {e}")))?;
        match key & 7 {
            0 => out.push(Field::Uint(field, read_varint(b, &mut at)?)),
            1 | 5 => {
                at += if key & 7 == 1 { 8 } else { 4 };
                if at > b.len() {
                    return Err(bad("a cut fixed field"));
                }
                out.push(Field::Fixed(field));
            }
            2 => {
                let n = usize::try_from(read_varint(b, &mut at)?)
                    .map_err(|e| bad(&format!("a length: {e}")))?;
                let end = at.checked_add(n).filter(|e| *e <= b.len());
                let v = end
                    .and_then(|e| b.get(at..e))
                    .ok_or_else(|| bad("a cut field"))?;
                at += n;
                out.push(Field::Bytes(field, v));
            }
            other => return Err(bad(&format!("wire type {other}"))),
        }
    }
    Ok(out)
}

/// A message in gRPC's frame: not compressed, its length, its bytes.
#[must_use]
pub fn frame(message: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(message.len() + 5);
    out.push(0);
    out.extend_from_slice(
        &u32::try_from(message.len())
            .unwrap_or(u32::MAX)
            .to_be_bytes(),
    );
    out.extend_from_slice(message);
    out
}

/// The first framed message in `b`: its bytes and how many bytes it took, or none yet.
///
/// # Errors
/// `engine` for a compressed message, which twin never asks for.
pub fn unframe(b: &[u8]) -> Result<Option<(&[u8], usize)>, Failure> {
    let Some(head) = b.get(..5) else {
        return Ok(None);
    };
    if head.first() != Some(&0) {
        return Err(bad("a compressed message"));
    }
    let mut len = [0u8; 4];
    len.copy_from_slice(head.get(1..5).unwrap_or(&[0; 4]));
    let n = usize::try_from(u32::from_be_bytes(len)).map_err(|e| bad(&format!("{e}")))?;
    Ok(b.get(5..5 + n).map(|m| (m, 5 + n)))
}

#[cfg(test)]
#[path = "proto_tests.rs"]
mod tests;
