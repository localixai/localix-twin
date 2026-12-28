//! What an OS's twins need on this Mac, as steps (docs/CONTRACT.md T69): the one state `twin setup`
//! says again whenever something in it changes, for a program that shows it to a person and for a
//! person's own terminal.

use crate::record::Os;
use crate::units::size;
use serde_json::{Value, json};

/// How far a step is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Its turn has not come.
    Waiting,
    /// It is being done.
    Running,
    /// What it is for is there.
    Done,
    /// It waits for something only a person can do.
    Person,
    /// It was not done, and `said` tells why.
    Failed,
}

impl State {
    /// As the contract spells it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Running => "running",
            Self::Done => "done",
            Self::Person => "person",
            Self::Failed => "failed",
        }
    }
}

/// What a step downloads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Load {
    /// Nothing.
    None,
    /// Something whose size is not known yet.
    Unsized,
    /// `size` bytes, `received` of which are here.
    Bytes {
        /// Here already.
        received: u64,
        /// In all.
        size: u64,
    },
}

impl Load {
    /// The bytes here, once there are any.
    const fn received(self) -> Option<u64> {
        match self {
            Self::Bytes { received, .. } if received > 0 => Some(received),
            Self::None | Self::Unsized | Self::Bytes { .. } => None,
        }
    }

    /// The bytes in all, where they are known.
    const fn size(self) -> Option<u64> {
        match self {
            Self::Bytes { size, .. } => Some(size),
            Self::None | Self::Unsized => None,
        }
    }

    /// The bytes still to come; none where that is not known.
    const fn left(self) -> Option<u64> {
        match self {
            Self::None => Some(0),
            Self::Unsized => None,
            Self::Bytes { received, size } => Some(size.saturating_sub(received)),
        }
    }
}

/// What brings a person to what only they can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// An address to open, behind a button that says `label`.
    Open {
        /// The button's words.
        label: &'static str,
        /// The address.
        url: &'static str,
    },
    /// The system's own administrator dialog, which `twin setup --accept-licenses` brings up.
    Admin {
        /// The button's words.
        label: &'static str,
    },
}

impl Act {
    fn to_json(self) -> Value {
        match self {
            Self::Open { label, url } => json!({ "label": label, "url": url }),
            Self::Admin { label } => json!({ "label": label, "run": "admin" }),
        }
    }
}

/// Terms a person accepts before what they are for is brought.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct License {
    /// What they are called.
    pub name: &'static str,
    /// Where to read them.
    pub url: &'static str,
}

/// One step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// Its name for programs.
    pub id: &'static str,
    /// Its name for people.
    pub name: &'static str,
    /// How far it is.
    pub state: State,
    /// What it downloads.
    pub load: Load,
    /// What it does now, why it failed, or what the person is to do.
    pub said: Option<String>,
    /// What brings the person there, in [`State::Person`].
    pub act: Option<Act>,
}

impl Step {
    /// A step that is `done` or waits for its turn.
    #[must_use]
    pub const fn new(id: &'static str, name: &'static str, done: bool, load: Load) -> Self {
        Self {
            id,
            name,
            state: if done { State::Done } else { State::Waiting },
            load,
            said: None,
            act: None,
        }
    }

    fn to_json(&self) -> Value {
        let mut v = json!({
            "id": self.id, "name": self.name, "state": self.state.as_str(),
            "received": self.load.received(), "size": self.load.size(), "said": self.said,
        });
        if let (Some(act), Value::Object(m)) = (self.act, &mut v) {
            m.insert("act".into(), act.to_json());
        }
        v
    }
}

/// Everything an OS's twins need.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setup {
    /// The OS.
    pub os: Os,
    /// The terms it is brought under.
    pub licenses: &'static [License],
    /// The steps, in the order they are done.
    pub steps: Vec<Step>,
}

impl Setup {
    /// Whether a twin of the OS can be made with nothing more to bring.
    #[must_use]
    pub fn ready(&self) -> bool {
        self.steps.iter().all(|s| s.state == State::Done)
    }

    /// The bytes still to come over all steps; none while a size is not known.
    #[must_use]
    pub fn download(&self) -> Option<u64> {
        self.steps
            .iter()
            .filter(|s| s.state != State::Done)
            .try_fold(0u64, |sum, s| Some(sum.saturating_add(s.load.left()?)))
    }

    /// The step called `id`.
    pub fn step(&mut self, id: &str) -> Option<&mut Step> {
        self.steps.iter_mut().find(|s| s.id == id)
    }

    /// The whole state as one JSON value. Terms are named while there is something to bring.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let ready = self.ready();
        let terms: &[License] = if ready { &[] } else { self.licenses };
        let licenses: Vec<Value> = terms
            .iter()
            .map(|l| json!({ "name": l.name, "url": l.url }))
            .collect();
        let steps: Vec<Value> = self.steps.iter().map(Step::to_json).collect();
        json!({ "setup": {
            "os": self.os.as_str(), "ready": ready, "download": self.download(),
            "licenses": licenses, "steps": steps,
        } })
    }

    /// The state for a person, a line a step, the terms after them.
    #[must_use]
    pub fn lines(&self) -> String {
        let mut out: Vec<String> = self.steps.iter().map(line).collect();
        if !self.ready() {
            out.extend(
                self.licenses
                    .iter()
                    .map(|l| format!("terms: {} ({})", l.name, l.url)),
            );
        }
        out.join("\n")
    }
}

/// One step for a person.
#[must_use]
pub fn line(s: &Step) -> String {
    let mut out = format!("{}: {}", s.name, s.state.as_str());
    if s.state != State::Done {
        match (s.load.received(), s.load.size()) {
            (Some(got), Some(all)) => {
                out = format!("{out}, {} of {}", size(got), size(all));
            }
            (None, Some(all)) => out = format!("{out}, {}", size(all)),
            (_, None) => {}
        }
    }
    if let Some(said) = &s.said {
        out = format!("{out}, {said}");
    }
    if let Some(Act::Open { url, .. }) = s.act {
        out = format!("{out} ({url})");
    }
    out
}

#[cfg(test)]
#[path = "setup_tests.rs"]
mod tests;
