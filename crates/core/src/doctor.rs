//! What is wrong with this Mac's twins and what mends it (docs/CONTRACT.md T70), as values.

use crate::record::Os;
use serde_json::{Value, json};

/// What mends a problem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fix {
    /// The twin is stopped, and started by this `twin`.
    Restart,
    /// `twin setup` of the OS.
    Setup,
    /// A newer `twin`.
    Update,
}

impl Fix {
    /// As the contract spells it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Restart => "restart",
            Self::Setup => "setup",
            Self::Update => "update",
        }
    }
}

/// One problem.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// Its name, the same at every look: its kind and what it is about.
    pub id: String,
    /// The twin it is about.
    pub twin: Option<String>,
    /// The OS it is about, where that is known.
    pub os: Option<Os>,
    /// What is wrong, for a person.
    pub said: String,
    /// What mends it; none when nothing `twin` does would.
    pub fix: Option<Fix>,
}

impl Problem {
    fn to_json(&self) -> Value {
        json!({
            "id": self.id, "twin": self.twin, "os": self.os.map(Os::as_str), "said": self.said,
            "fix": self.fix.map(Fix::as_str),
        })
    }
}

/// The answer of `twin doctor --json`.
#[must_use]
pub fn to_json(problems: &[Problem]) -> Value {
    let all: Vec<Value> = problems.iter().map(Problem::to_json).collect();
    json!({ "problems": all })
}

/// The answer for a person: a line a problem, and under it what mends it.
#[must_use]
pub fn lines(problems: &[Problem]) -> String {
    if problems.is_empty() {
        return "nothing is wrong".to_owned();
    }
    let line = |p: &Problem| match p.fix {
        Some(Fix::Restart | Fix::Setup) => {
            format!("{}\n  mended by `twin doctor --fix {}`", p.said, p.id)
        }
        Some(Fix::Update) => format!("{}\n  mended by a newer twin", p.said),
        None => p.said.clone(),
    };
    problems.iter().map(line).collect::<Vec<_>>().join("\n")
}

/// A version's numbers; what follows a `-` or a `+` says nothing here.
fn numbers(version: &str) -> Vec<u64> {
    let plain = version.split(['-', '+']).next().unwrap_or_default();
    plain.split('.').map(|n| n.parse().unwrap_or(0)).collect()
}

/// Whether a machine started by `ran` is run by an older `twin` than `now`. `ran` is none for one
/// that does not say, as every `twin` up to 0.3.0.
#[must_use]
pub fn is_older(ran: Option<&str>, now: &str) -> bool {
    ran.is_none_or(|ran| numbers(ran) < numbers(now))
}

#[cfg(test)]
#[path = "doctor_tests.rs"]
mod tests;
