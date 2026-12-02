//! A twin's name: `^[a-z0-9][a-z0-9-]{0,62}$` (docs/CONTRACT.md §1). Made only by `parse`, so a
//! `TwinName` is always a valid directory name.

use crate::code::{Code, Failure};
use std::fmt;

/// A valid twin name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TwinName(String);

impl TwinName {
    /// Checks `text` against the name rule.
    ///
    /// # Errors
    /// `invalid_name` when it does not match.
    pub fn parse(text: &str) -> Result<Self, Failure> {
        let mut chars = text.chars();
        let first_ok = chars
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
        let rest_ok = chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if first_ok && rest_ok && text.len() <= 63 {
            Ok(Self(text.to_owned()))
        } else {
            Err(Failure::new(
                Code::InvalidName,
                format!(
                    "invalid name {text:?}: lowercase letters, digits and '-', starting with a letter or digit, at most 63"
                ),
            ))
        }
    }

    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for TwinName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
#[path = "name_tests.rs"]
mod tests;
