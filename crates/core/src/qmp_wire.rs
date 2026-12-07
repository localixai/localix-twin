//! QEMU's machine protocol, QMP (docs/CONTRACT.md T62, T63): the commands the runner sends, as
//! one JSON line each, and a reader of what QEMU sends back (its greeting, answers matched by id,
//! errors and events), fed bytes as they arrive in any pieces. Sockets are the adapters'.

use crate::code::{Code, Failure};
use serde_json::{Map, Value, json};

/// The longest line read; QEMU's are far shorter, so more is a fault, not a message.
pub const MAX_LINE: usize = 1024 * 1024;

/// A machine state saved inside the twin's disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavedState {
    /// The image's settled desktop (T61), loaded by a clone's first start.
    Ready,
    /// The twin's own, written by `down --suspend`.
    Suspend,
}

impl SavedState {
    /// Its name inside the disk.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Suspend => "suspend",
        }
    }
}

/// A VNC password: eight letters or digits, all VNC authentication reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VncPassword(String);

impl VncPassword {
    /// The password eight random bytes make, each picking one of 62 letters and digits.
    #[must_use]
    pub fn from_random(bytes: [u8; 8]) -> Self {
        const ALPHABET: &[u8; 62] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
        Self(
            bytes
                .iter()
                .map(|b| char::from(ALPHABET.get(usize::from(*b) % 62).copied().unwrap_or(b'A')))
                .collect(),
        )
    }

    /// The password.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What the runner asks of QEMU.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Leaves the greeting's negotiation; nothing else is answered before it.
    Capabilities,
    /// Sets the screen's password (T63).
    ChangeVncPassword(VncPassword),
    /// Presses the power button.
    SystemPowerdown,
    /// Pauses the machine.
    Stop,
    /// Resumes it.
    Cont,
    /// Ends QEMU.
    Quit,
    /// Asks whether the machine runs.
    QueryStatus,
    /// Saves the machine's state inside its disk.
    SaveVm(SavedState),
    /// Loads a state saved inside its disk.
    LoadVm(SavedState),
}

impl Command {
    /// The command as one line, carrying `id`.
    #[must_use]
    pub fn encode(&self, id: u64) -> String {
        let (execute, arguments) = match self {
            Self::Capabilities => ("qmp_capabilities", None),
            Self::ChangeVncPassword(p) => {
                ("change-vnc-password", Some(json!({"password": p.as_str()})))
            }
            Self::SystemPowerdown => ("system_powerdown", None),
            Self::Stop => ("stop", None),
            Self::Cont => ("cont", None),
            Self::Quit => ("quit", None),
            Self::QueryStatus => ("query-status", None),
            Self::SaveVm(s) => monitor(format!("savevm {}", s.as_str())),
            Self::LoadVm(s) => monitor(format!("loadvm {}", s.as_str())),
        };
        let mut m = Map::new();
        m.insert("execute".into(), execute.into());
        m.insert("id".into(), id.into());
        if let Some(a) = arguments {
            m.insert("arguments".into(), a);
        }
        format!("{}\n", Value::Object(m))
    }
}

/// A monitor command line: snapshots have no QMP command of their own that waits for them.
fn monitor(line: String) -> (&'static str, Option<Value>) {
    ("human-monitor-command", Some(json!({"command-line": line})))
}

/// What a monitor command printed: nothing on success, `Error: …` otherwise.
///
/// # Errors
/// `engine`, carrying QEMU's words, when it printed an error.
pub fn hmp_outcome(text: &str) -> Result<(), Failure> {
    let said = text.trim();
    if said.is_empty() {
        Ok(())
    } else {
        Err(Failure::new(Code::Engine, format!("QEMU: {said}")))
    }
}

/// The events the runner acts on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventName {
    /// The machine stopped for good: the guest shut down or QEMU was asked to.
    Shutdown,
    /// The power button was pressed.
    Powerdown,
    /// The machine paused.
    Stop,
    /// The machine runs again.
    Resume,
    /// The machine reset.
    Reset,
    /// Any other, by name.
    Other(String),
}

/// One message from QEMU.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    /// The first line: QEMU's version.
    Greeting {
        /// `major.minor.micro`.
        version: String,
    },
    /// A command's answer.
    Return {
        /// The command's id.
        id: Option<u64>,
        /// What it returned.
        value: Value,
    },
    /// A command's failure.
    Error {
        /// The command's id.
        id: Option<u64>,
        /// QEMU's class of error.
        class: String,
        /// Its words.
        desc: String,
    },
    /// Something that happened to the machine.
    Event {
        /// What.
        name: EventName,
        /// Its details.
        data: Value,
    },
}

/// Reads messages from a stream of bytes, one per line.
#[derive(Debug, Default)]
pub struct Reader {
    held: Vec<u8>,
    skipping: bool,
}

impl Reader {
    /// Takes bytes as they arrived.
    pub fn push(&mut self, bytes: &[u8]) {
        self.held.extend_from_slice(bytes);
    }
}

/// The whole messages held, in order; `None` until another is whole. A line that is no QMP
/// message, or is longer than [`MAX_LINE`], is an `engine` failure, and reading goes on after it.
impl Iterator for Reader {
    type Item = Result<Message, Failure>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let Some(end) = self.held.iter().position(|b| *b == b'\n') else {
                if self.held.len() > MAX_LINE && !self.skipping {
                    self.held.clear();
                    self.skipping = true;
                    return Some(Err(too_long()));
                }
                if self.skipping {
                    self.held.clear();
                }
                return None;
            };
            let line: Vec<u8> = self.held.drain(..=end).collect();
            if std::mem::take(&mut self.skipping) {
                continue;
            }
            if line.len() > MAX_LINE + 2 {
                return Some(Err(too_long()));
            }
            let text = String::from_utf8_lossy(&line);
            if !text.trim().is_empty() {
                return Some(decode(text.trim()));
            }
        }
    }
}

fn too_long() -> Failure {
    Failure::new(Code::Engine, format!("QMP: a line over {MAX_LINE} bytes"))
}

/// One line as a message.
fn decode(line: &str) -> Result<Message, Failure> {
    let bad = |why: &str| Failure::new(Code::Engine, format!("QMP: {why}: {line:.200}"));
    let value: Value = serde_json::from_str(line).map_err(|e| bad(&e.to_string()))?;
    let Value::Object(m) = value else {
        return Err(bad("not an object"));
    };
    let id = m.get("id").and_then(Value::as_u64);
    let text = |v: Option<&Value>| v.and_then(Value::as_str).unwrap_or_default().to_owned();
    if let Some(q) = m.get("QMP") {
        let part = |k: &str| {
            q.pointer(&format!("/version/qemu/{k}"))
                .and_then(Value::as_u64)
                .unwrap_or_default()
        };
        Ok(Message::Greeting {
            version: format!("{}.{}.{}", part("major"), part("minor"), part("micro")),
        })
    } else if let Some(value) = m.get("return") {
        Ok(Message::Return {
            id,
            value: value.clone(),
        })
    } else if let Some(e) = m.get("error") {
        Ok(Message::Error {
            id,
            class: text(e.get("class")),
            desc: text(e.get("desc")),
        })
    } else if let Some(name) = m.get("event").and_then(Value::as_str) {
        Ok(Message::Event {
            name: event_name(name),
            data: m.get("data").cloned().unwrap_or(Value::Null),
        })
    } else {
        Err(bad("no greeting, return, error or event"))
    }
}

fn event_name(name: &str) -> EventName {
    match name {
        "SHUTDOWN" => EventName::Shutdown,
        "POWERDOWN" => EventName::Powerdown,
        "STOP" => EventName::Stop,
        "RESUME" => EventName::Resume,
        "RESET" => EventName::Reset,
        other => EventName::Other(other.to_owned()),
    }
}

#[cfg(test)]
#[path = "qmp_wire_tests.rs"]
mod tests;
