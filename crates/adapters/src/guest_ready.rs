//! The agent's `ready` (docs/CONTRACT.md T57, T64): it answers once the user is signed in on the
//! screen, the desktop is drawn and no system dialog is open, or once the time asked for passed,
//! with what it sees. The scale is said, never waited for: it changes only at the next sign-in.
//! The Windows agent answers it; elsewhere it is `unsupported` until built.

use serde_json::Value;
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_core::ready::{AgentReady, Dialog};
use twin_vz::desktop::{self, Seen};

/// What `seen` says, as the contract's answer.
#[must_use]
pub fn answer(seen: &Seen) -> AgentReady {
    AgentReady {
        session: seen.session,
        desktop: seen.desktop,
        dialogs: seen
            .dialogs
            .iter()
            .map(|(title, owner)| Dialog {
                title: title.clone(),
                owner: owner.clone(),
            })
            .collect(),
        scale_percent: seen.dpi.saturating_mul(100) / 96,
    }
}

/// Whether the agent stops waiting at `seen`.
#[must_use]
pub fn settled(seen: &Seen) -> bool {
    seen.session && seen.desktop && seen.dialogs.is_empty()
}

/// Waits up to `timeout_ms` (none: answers at once) and answers what is seen.
///
/// # Errors
/// `unsupported` where the desktop cannot be looked at, `guest` when its events cannot be heard.
pub fn wait(timeout_ms: Option<u64>) -> Result<Value, Failure> {
    if !cfg!(windows) {
        return Err(Failure::new(
            Code::Unsupported,
            "ready is answered by the Windows agent alone for now",
        ));
    }
    let within = Duration::from_millis(timeout_ms.unwrap_or(0));
    desktop::wait(&settled, within)
        .map(|s| answer(&s).to_json())
        .map_err(|e| Failure::new(Code::Guest, format!("ready: {e}")))
}

#[cfg(test)]
#[path = "guest_ready_tests.rs"]
mod tests;
