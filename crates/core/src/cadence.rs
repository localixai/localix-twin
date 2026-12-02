//! Typing at a person's pace (docs/CONTRACT.md T47): each character's key events with the time
//! they are due. The gap is the mean for the rate, varied by up to a quarter by a hash of the
//! character and its place, so the same text always has the same rhythm and nothing here needs a
//! random source; a space or punctuation is followed by a longer pause, as people make one.

use crate::code::Failure;
use crate::keys::{KeyEvent, type_text};
use crate::motion::Timed;

/// The rates `--cps` takes.
pub const RATES: std::ops::RangeInclusive<u32> = 1..=100;

/// How much longer the gap after a space or punctuation is.
const AFTER_PAUSE: f64 = 1.6;

fn spread(index: usize, ch: char) -> f64 {
    // FNV-1a over the place and the character: a fixed, well-mixed number per position.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in index
        .to_le_bytes()
        .into_iter()
        .chain(u32::from(ch).to_le_bytes())
    {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "a value below 1000 is exact in f64"
    )]
    let unit = (h % 1000) as f64 / 999.0;
    (unit - 0.5) * 0.5
}

const fn pauses_after(ch: char) -> bool {
    matches!(ch, ' ' | '.' | ',' | ';' | ':' | '!' | '?' | '\n' | '\t')
}

/// The events that type `text` at about `cps` characters a second, each due at its time; the
/// first character goes at once.
///
/// # Errors
/// `usage` for a rate outside `RATES`.
pub fn paced(text: &str, cps: u32) -> Result<Vec<Timed<KeyEvent>>, Failure> {
    if !RATES.contains(&cps) {
        return Err(Failure::usage(format!(
            "--cps: from {} to {} characters a second",
            RATES.start(),
            RATES.end()
        )));
    }
    let mean = 1000.0 / f64::from(cps);
    let mut out = Vec::with_capacity(text.len() * 2);
    let mut at = 0.0_f64;
    let mut prev: Option<char> = None;
    for (i, ch) in text.chars().enumerate() {
        if let Some(p) = prev {
            let after = if pauses_after(p) { AFTER_PAUSE } else { 1.0 };
            at += mean * (1.0 + spread(i, ch)) * after;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a sum of positive gaps, far below u32::MAX for any text typed"
        )]
        let at_ms = at.round() as u32;
        let mut buf = [0u8; 4];
        for event in type_text(ch.encode_utf8(&mut buf)) {
            out.push(Timed { at_ms, event });
        }
        prev = Some(ch);
    }
    Ok(out)
}

#[cfg(test)]
#[path = "cadence_tests.rs"]
mod tests;
