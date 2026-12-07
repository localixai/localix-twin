//! Names on a FAT volume (docs/CONTRACT.md T59): what a long name may hold, the 8.3 name every
//! entry carries (the name itself when it is one, else an alias with a numeric tail unique in its
//! folder) and the long-name entries that carry the rest in UTF-16.

use crate::code::{Code, Failure};
use std::collections::BTreeSet;

/// Characters an 8.3 name may hold besides upper-case letters and digits.
const SHORT_EXTRA: &[u8] = b"!#$%&'()-@^_`{}~";
/// Characters no FAT name holds.
const FORBIDDEN: &[char] = &['"', '*', '/', ':', '<', '>', '?', '\\', '|'];
/// UTF-16 units one long-name entry carries.
const PER_ENTRY: usize = 13;

/// An 8.3 name as an entry stores it: eight bytes of name, three of extension, space-padded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ShortName(pub [u8; 11]);

impl ShortName {
    /// The name itself when it is an upper-case 8.3 name, so it needs no long-name entries.
    #[must_use]
    pub fn exact(name: &str) -> Option<Self> {
        let (base, ext) = name.split_once('.').unwrap_or((name, ""));
        let ok = |s: &str, max: usize| s.len() <= max && s.bytes().all(short_char);
        (!base.is_empty() && ok(base, 8) && ok(ext, 3) && (ext.is_empty() == !name.contains('.')))
            .then(|| Self::of(base.as_bytes(), ext.as_bytes()))
    }

    /// An alias for a name that is no 8.3 name: up to six characters of it, `~n`, up to three of
    /// its extension, the lowest `n` no name in `taken` has.
    #[must_use]
    pub fn for_name(name: &str, taken: &BTreeSet<[u8; 11]>) -> Self {
        let upper = name.to_uppercase();
        let (base, ext) = upper.rsplit_once('.').unwrap_or((&upper, ""));
        let keep = |s: &str| -> Vec<u8> {
            s.bytes()
                .filter(|b| b.is_ascii() && *b != b' ' && *b != b'.')
                .map(|b| if short_char(b) { b } else { b'_' })
                .collect()
        };
        let mut base = keep(base);
        if base.is_empty() {
            base.push(b'_');
        }
        let ext: Vec<u8> = keep(ext).into_iter().take(3).collect();
        (1u32..)
            .map(|n| {
                let tail = format!("~{n}");
                let room = 8usize.saturating_sub(tail.len()).min(6);
                let mut b: Vec<u8> = base.iter().copied().take(room).collect();
                b.extend_from_slice(tail.as_bytes());
                Self::of(&b, &ext)
            })
            .find(|s| !taken.contains(&s.0))
            .unwrap_or(Self(*b"_          "))
    }

    fn of(base: &[u8], ext: &[u8]) -> Self {
        let mut s = [b' '; 11];
        for (d, b) in s.iter_mut().zip(base.iter().take(8)) {
            *d = *b;
        }
        for (d, b) in s.iter_mut().skip(8).zip(ext.iter().take(3)) {
            *d = *b;
        }
        Self(s)
    }
}

fn short_char(b: u8) -> bool {
    b.is_ascii_uppercase() || b.is_ascii_digit() || SHORT_EXTRA.contains(&b)
}

/// Whether FAT can hold `name` as a long name.
///
/// # Errors
/// `engine` for an empty name, `.` or `..`, a name over 255 UTF-16 units, one ending in a dot or a
/// space, or holding a control character or one of `"*/:<>?\|`.
pub fn valid(name: &str) -> Result<(), Failure> {
    let bad = name.is_empty()
        || name == "."
        || name == ".."
        || name.encode_utf16().count() > 255
        || name.ends_with(['.', ' '])
        || name
            .chars()
            .any(|c| c.is_control() || FORBIDDEN.contains(&c));
    if bad {
        Err(Failure::new(
            Code::Engine,
            format!("{name:?} cannot be a name on a FAT volume"),
        ))
    } else {
        Ok(())
    }
}

/// The checksum of an 8.3 name its long-name entries carry.
#[must_use]
pub fn checksum(s: &ShortName) -> u8 {
    s.0.iter()
        .fold(0u8, |sum, b| sum.rotate_right(1).wrapping_add(*b))
}

/// The long-name entries of `name`, in the order they are written: the last part first, marked
/// `0x40`, down to part 1; the 8.3 entry `short` follows them.
#[must_use]
pub fn long_entries(name: &str, short: &ShortName) -> Vec<[u8; 32]> {
    let units: Vec<u16> = name.encode_utf16().collect();
    let parts = units.len().div_ceil(PER_ENTRY);
    let sum = checksum(short);
    (1..=parts)
        .rev()
        .map(|part| {
            let mut e = [0u8; 32];
            let seq = u8::try_from(part).unwrap_or(0x3F);
            e[0] = if part == parts { seq | 0x40 } else { seq };
            e[11] = 0x0F;
            e[13] = sum;
            let offsets = (1..11)
                .step_by(2)
                .chain((14..26).step_by(2))
                .chain((28..32).step_by(2));
            for (k, at) in offsets.enumerate() {
                let i = (part - 1) * PER_ENTRY + k;
                let unit = match i.cmp(&units.len()) {
                    std::cmp::Ordering::Less => units.get(i).copied().unwrap_or(0),
                    std::cmp::Ordering::Equal => 0,
                    std::cmp::Ordering::Greater => 0xFFFF,
                };
                if let Some(slot) = e.get_mut(at..at + 2) {
                    slot.copy_from_slice(&unit.to_le_bytes());
                }
            }
            e
        })
        .collect()
}

#[cfg(test)]
#[path = "fat32_name_tests.rs"]
mod tests;
