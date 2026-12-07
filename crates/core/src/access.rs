//! What the guest's agent may do on its own screen (docs/CONTRACT.md T41): Accessibility, Screen
//! Recording, and Automation of the apps its scripts drive. macOS asks a person for each, on the
//! screen, the first time a program uses it, and the programs the agent starts act with the
//! agent's answers; knowing them up front saves a run that fails on "not allowed assistive
//! access" or "could not create image from display".

use crate::code::{Code, Failure};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The apps whose Automation the agent's scripts need: System Events (keys, windows, the desktop
/// picture) and Finder.
pub const AUTOMATION_TARGETS: [&str; 2] = ["com.apple.systemevents", "com.apple.finder"];

/// Whether the agent may send an app Apple events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Automation {
    /// It may.
    Allowed,
    /// A person said no.
    Denied,
    /// Never answered: the first use asks.
    Ask,
    /// The app does not run, so the OS cannot tell.
    NotRunning,
    /// The OS answered with another status.
    Failed(i32),
}

impl Automation {
    /// From the status `AEDeterminePermissionToAutomateTarget` gives without asking.
    #[must_use]
    pub const fn from_status(status: i32) -> Self {
        match status {
            0 => Self::Allowed,
            -1743 => Self::Denied,
            -1744 => Self::Ask,
            -600 => Self::NotRunning,
            other => Self::Failed(other),
        }
    }

    /// Its name on the wire and in answers.
    #[must_use]
    pub fn as_text(self) -> String {
        match self {
            Self::Allowed => "allowed".into(),
            Self::Denied => "denied".into(),
            Self::Ask => "ask".into(),
            Self::NotRunning => "notRunning".into(),
            Self::Failed(s) => format!("error {s}"),
        }
    }

    fn parse(text: &str) -> Option<Self> {
        match text {
            "allowed" => Some(Self::Allowed),
            "denied" => Some(Self::Denied),
            "ask" => Some(Self::Ask),
            "notRunning" => Some(Self::NotRunning),
            other => other
                .strip_prefix("error ")
                .and_then(|s| s.parse().ok())
                .map(Self::Failed),
        }
    }
}

/// What the agent may do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Permissions {
    /// Accessibility: keystrokes and clicks through System Events, other apps' windows.
    pub accessibility: bool,
    /// Screen & System Audio Recording: pictures of the display.
    pub screen_capture: bool,
    /// Automation, by the target app's bundle identifier.
    pub automation: BTreeMap<String, Automation>,
    /// Whether the twin's disk approves the agent's captures without macOS's "bypass the system
    /// private window picker" question, which no synthetic input can answer. Added by the host,
    /// which writes that approval on a stopped disk; the agent cannot read the store it lives in,
    /// so its own answer leaves it out (`None`, as for a twin the host does not run).
    pub without_picker: Option<bool>,
}

impl Permissions {
    /// The answer's fields.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let auto: Map<String, Value> = self
            .automation
            .iter()
            .map(|(k, v)| (k.clone(), json!(v.as_text())))
            .collect();
        let mut v = json!({
            "accessibility": self.accessibility,
            "screenCapture": self.screen_capture,
            "automation": auto,
        });
        if let (Some(known), Some(o)) = (self.without_picker, v.as_object_mut()) {
            o.insert("captureWithoutPicker".into(), json!(known));
        }
        v
    }

    /// Reads an agent's answer.
    ///
    /// # Errors
    /// `guest` for an answer without these fields.
    pub fn from_json(v: &Value) -> Result<Self, Failure> {
        let bad = |what: &str| {
            Failure::new(
                Code::Guest,
                format!("the agent's permissions answer has no {what}"),
            )
        };
        let flag = |k: &str| v.get(k).and_then(Value::as_bool).ok_or_else(|| bad(k));
        let automation = v
            .get("automation")
            .and_then(Value::as_object)
            .ok_or_else(|| bad("automation"))?
            .iter()
            .map(|(k, a)| {
                let a = a.as_str().and_then(Automation::parse);
                a.map(|a| (k.clone(), a)).ok_or_else(|| bad(k))
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            accessibility: flag("accessibility")?,
            screen_capture: flag("screenCapture")?,
            automation,
            without_picker: v.get("captureWithoutPicker").and_then(Value::as_bool),
        })
    }

    /// One line each, for a person.
    #[must_use]
    pub fn lines(&self) -> String {
        let yes = |b: bool| if b { "allowed" } else { "not allowed" };
        let mut out = vec![
            format!("accessibility: {}", yes(self.accessibility)),
            format!("screen recording: {}", yes(self.screen_capture)),
        ];
        out.extend(
            self.automation
                .iter()
                .map(|(k, a)| format!("automation of {k}: {}", a.as_text())),
        );
        out.extend(self.without_picker.map(|known| {
            if known {
                "screen capture without the picker: approved".to_owned()
            } else {
                "screen capture without the picker: not approved, so a capture in the guest asks on the screen; approve it with `twin down <name>`, then `twin up <name>`".to_owned()
            }
        }));
        out.join("\n")
    }
}

#[cfg(test)]
#[path = "access_tests.rs"]
mod tests;
