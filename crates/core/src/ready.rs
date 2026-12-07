//! Whether a twin is ready (docs/CONTRACT.md T57), one meaning for every OS: its agent announced
//! itself, its user is signed in, its desktop is drawn, no dialog is open and its screen is at the
//! image's scale. This module decides from what was seen; seeing it (the announcement, the agent's
//! `ready` answer, the screen's frames) is the adapters', each awaited on its event.

use crate::code::{Code, Failure};
use serde_json::{Value, json};

/// A window the agent counts as a dialog: a system prompt or a first-run page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dialog {
    /// Its title.
    pub title: String,
    /// The program that owns it.
    pub owner: String,
}

/// What the guest's agent answers to `ready`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentReady {
    /// The image's user is signed in on the screen.
    pub session: bool,
    /// The desktop is drawn: the Dock, the panel, the taskbar.
    pub desktop: bool,
    /// The dialogs open.
    pub dialogs: Vec<Dialog>,
    /// The screen's scale, in percent.
    pub scale_percent: u32,
}

impl AgentReady {
    /// Reads the agent's answer.
    ///
    /// # Errors
    /// `guest` for an error answer (an agent that does not know `ready` is older than this
    /// `twin`) or an answer missing a field.
    pub fn from_answer(v: &Value) -> Result<Self, Failure> {
        if let Some(e) = v.get("error") {
            let message = e.get("message").and_then(Value::as_str).unwrap_or_default();
            return Err(Failure::new(
                Code::Guest,
                if e.get("code").and_then(Value::as_str) == Some("usage") {
                    format!(
                        "the image's agent is older than this twin and does not know ready: {message}"
                    )
                } else {
                    format!("ready: {message}")
                },
            ));
        }
        let malformed = || Failure::new(Code::Guest, format!("ready: the agent answered {v:.200}"));
        let flag = |k: &str| v.get(k).and_then(Value::as_bool).ok_or_else(malformed);
        let dialogs = v
            .get("dialogs")
            .and_then(Value::as_array)
            .ok_or_else(malformed)?
            .iter()
            .map(|d| {
                let text = |k: &str| {
                    d.get(k)
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                        .ok_or_else(malformed)
                };
                Ok(Dialog {
                    title: text("title")?,
                    owner: text("owner")?,
                })
            })
            .collect::<Result<Vec<_>, Failure>>()?;
        Ok(Self {
            session: flag("session")?,
            desktop: flag("desktop")?,
            dialogs,
            scale_percent: v
                .get("scalePercent")
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(malformed)?,
        })
    }

    /// The `ready` field of `up`'s answer.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let dialogs: Vec<Value> = self
            .dialogs
            .iter()
            .map(|d| json!({"title": d.title, "owner": d.owner}))
            .collect();
        json!({"session": self.session, "desktop": self.desktop, "dialogs": dialogs, "scalePercent": self.scale_percent})
    }
}

/// What ready means for one image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Want {
    /// The image's scale, in percent.
    pub scale_percent: u32,
    /// Whether the host also sees the desktop on the screen (macOS's Dock, `desktop::drawn`).
    pub screen_check: bool,
}

impl Want {
    /// A macOS image: 2x, the Dock seen on the screen too.
    pub const MACOS: Self = Self {
        scale_percent: 200,
        screen_check: true,
    };
    /// A Windows image: 200 %.
    pub const WINDOWS: Self = Self {
        scale_percent: 200,
        screen_check: false,
    };

    /// A Linux image of a display of `ppi`: 200 % from 192, else 100 %.
    #[must_use]
    pub const fn linux(ppi: u32) -> Self {
        Self {
            scale_percent: if ppi >= 192 { 200 } else { 100 },
            screen_check: false,
        }
    }
}

/// What was seen of the twin so far.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    /// Its agent announced itself.
    pub announced: bool,
    /// The agent's `ready` answer, once it came.
    pub agent: Option<AgentReady>,
    /// The host saw the desktop drawn on the screen (read only where [`Want::screen_check`]).
    pub screen_drawn: bool,
}

/// A fact still awaited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Awaited {
    /// The agent's announcement.
    Announcement,
    /// The agent's `ready` answer.
    Agent,
    /// The user signed in.
    Session,
    /// The desktop drawn, as the agent sees it.
    Desktop,
    /// The desktop drawn on the screen.
    Screen,
}

impl Awaited {
    const fn what(self) -> &'static str {
        match self {
            Self::Announcement => "the agent's announcement",
            Self::Agent => "the agent's ready answer",
            Self::Session => "the user signed in",
            Self::Desktop => "the desktop drawn",
            Self::Screen => "the desktop on the screen",
        }
    }
}

/// The decision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Ready.
    Ready,
    /// A fact is still awaited.
    Waiting(Awaited),
    /// Dialogs are open.
    Dialogs(Vec<Dialog>),
    /// The screen is at another scale.
    Scale {
        /// The scale seen.
        got: u32,
        /// The image's.
        want: u32,
    },
}

/// Whether the twin is ready, and if not, why. An open dialog comes first: it is what keeps the
/// rest from happening.
#[must_use]
pub fn decide(want: &Want, f: &Facts) -> Verdict {
    let Some(a) = f.agent.as_ref().filter(|_| f.announced) else {
        return Verdict::Waiting(if f.announced {
            Awaited::Agent
        } else {
            Awaited::Announcement
        });
    };
    if !a.dialogs.is_empty() {
        Verdict::Dialogs(a.dialogs.clone())
    } else if !a.session {
        Verdict::Waiting(Awaited::Session)
    } else if !a.desktop {
        Verdict::Waiting(Awaited::Desktop)
    } else if want.screen_check && !f.screen_drawn {
        Verdict::Waiting(Awaited::Screen)
    } else if a.scale_percent != want.scale_percent {
        Verdict::Scale {
            got: a.scale_percent,
            want: want.scale_percent,
        }
    } else {
        Verdict::Ready
    }
}

/// What `up --wait` answers when its time is up with the twin as `v` says.
///
/// # Errors
/// `guest` naming the dialogs or both scales; `timeout` naming the fact still awaited.
pub fn at_deadline(v: &Verdict) -> Result<(), Failure> {
    match v {
        Verdict::Ready => Ok(()),
        Verdict::Waiting(w) => Err(Failure::new(
            Code::Timeout,
            format!("not ready: waiting for {}", w.what()),
        )),
        Verdict::Dialogs(d) => {
            let named: Vec<String> = d
                .iter()
                .map(|d| format!("{:?} ({})", d.title, d.owner))
                .collect();
            Err(Failure::new(
                Code::Guest,
                format!("not ready: a dialog is open: {}", named.join(", ")),
            ))
        }
        Verdict::Scale { got, want } => Err(Failure::new(
            Code::Guest,
            format!("not ready: the screen is at {got} %, the image's scale is {want} %"),
        )),
    }
}

#[cfg(test)]
#[path = "ready_tests.rs"]
mod tests;
