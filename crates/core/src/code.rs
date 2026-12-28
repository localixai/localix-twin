//! The error codes of the contract (docs/CONTRACT.md §3): what every failure is called on the
//! command line, in MCP results and in the agent's answers. The app maps them to exit codes.

use std::fmt;

/// One failure's code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    /// An unknown command or flag, or a bad value.
    Usage,
    /// The twin does not exist.
    NotFound,
    /// A twin of that name exists already.
    Exists,
    /// A name outside `^[a-z0-9][a-z0-9-]{0,62}$`.
    InvalidName,
    /// An endpoint does not answer.
    Unreachable,
    /// The screen refused the password.
    Auth,
    /// A deadline passed.
    Timeout,
    /// The engine failed.
    Engine,
    /// The agent answered with a failure.
    Guest,
    /// This engine or OS cannot do it.
    Unsupported,
    /// Terms a person has to accept first.
    Consent,
}

impl Code {
    /// The code as the contract spells it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Usage => "usage",
            Self::NotFound => "not_found",
            Self::Exists => "exists",
            Self::InvalidName => "invalid_name",
            Self::Unreachable => "unreachable",
            Self::Auth => "auth",
            Self::Timeout => "timeout",
            Self::Engine => "engine",
            Self::Guest => "guest",
            Self::Unsupported => "unsupported",
            Self::Consent => "consent",
        }
    }
}

/// A failure: its code and a message for a person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    /// What kind of failure it is.
    pub code: Code,
    /// What went wrong, in words.
    pub message: String,
}

impl Failure {
    /// A failure of `code` saying `message`.
    pub fn new(code: Code, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    /// A usage failure.
    pub fn usage(message: impl Into<String>) -> Self {
        Self::new(Code::Usage, message)
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code.as_str(), self.message)
    }
}

impl std::error::Error for Failure {}
