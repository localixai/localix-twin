//! The agent's token (docs/CONTRACT.md T24, T64): 32 bytes as 64 hex digits, the secret a host
//! proves on every connection to an agent that listens beyond this Mac's own sockets. The host's
//! first line is its hello, `{"token":"<hex>"}`; the runner of a `qemu` twin answers the agent's
//! announcement with the same line, which is how the guest learns it.

use crate::code::{Code, Failure};
use serde_json::{Value, json};

/// A token, made only by [`Token::parse`].
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Token(…)")
    }
}

impl Token {
    /// Reads a token from text, surrounding white space ignored.
    ///
    /// # Errors
    /// `usage` unless it is 64 hex digits.
    pub fn parse(text: &str) -> Result<Self, Failure> {
        let t = text.trim();
        if t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit()) {
            Ok(Self(t.to_ascii_lowercase()))
        } else {
            Err(Failure::new(Code::Usage, "an agent token is 64 hex digits"))
        }
    }

    /// The hex digits, to be written where only their owner reads them.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The hello line, without its line ending.
    #[must_use]
    pub fn hello(&self) -> String {
        json!({ "token": self.0 }).to_string()
    }

    /// The token a hello line carries, if it is one.
    #[must_use]
    pub fn from_hello(line: &str) -> Option<Self> {
        let v: Value = serde_json::from_str(line.trim()).ok()?;
        Self::parse(v.get("token")?.as_str()?).ok()
    }

    /// Whether `line` is the hello of this token; every byte is compared, so the time taken says
    /// nothing about how much of a guess was right.
    #[must_use]
    pub fn heard_in(&self, line: &str) -> bool {
        Self::from_hello(line).is_some_and(|t| {
            t.0.bytes()
                .zip(self.0.bytes())
                .fold(0u8, |acc, (a, b)| acc | (a ^ b))
                == 0
        })
    }
}

#[cfg(test)]
#[path = "agent_token_tests.rs"]
mod tests;
