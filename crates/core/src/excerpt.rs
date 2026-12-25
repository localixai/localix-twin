//! A long output as a reader with a limited memory gets it: its two ends and how much is between
//! them (docs/CONTRACT.md T30).

/// The most bytes of one stream an agent is given; half from each end of a longer one.
pub const EXCERPT: usize = 32 * 1024;

/// `text`, or its first and last [`EXCERPT`] / 2 bytes with a line between saying how many were
/// left out. No character is split.
#[must_use]
pub fn excerpt(text: &str) -> String {
    if text.len() <= EXCERPT {
        return text.to_owned();
    }
    // The nearest character boundaries inside each half; a character is at most four bytes.
    let edge = |mut at: usize, step: fn(usize) -> usize| {
        while !text.is_char_boundary(at) {
            at = step(at);
        }
        at
    };
    let head = edge(EXCERPT / 2, |at| at - 1);
    let tail = edge(text.len() - EXCERPT / 2, |at| at + 1);
    let (Some(start), Some(end)) = (text.get(..head), text.get(tail..)) else {
        return text.to_owned();
    };
    format!("{start}\n[... {} bytes left out ...]\n{end}", tail - head)
}

#[cfg(test)]
#[path = "excerpt_tests.rs"]
mod tests;
