//! What a twin's agent may do on its own screen (docs/CONTRACT.md T41): read here by the agent
//! from the OS, and asked of a twin's agent by the host. Reading changes nothing and asks no one.

use crate::agent_client::call;
use crate::engine::for_kind;
use crate::twins::Twins;
use serde_json::json;
use twin_core::access::{AUTOMATION_TARGETS, Automation, Permissions};
use twin_core::code::{Code, Failure};

/// What this process may do: the agent's answer to `permissions`.
///
/// # Errors
/// `unsupported` where the OS has no such permissions (not macOS).
pub fn local() -> Result<Permissions, Failure> {
    let none = || {
        Failure::new(
            Code::Unsupported,
            "only a macOS guest has screen permissions",
        )
    };
    let mut automation = std::collections::BTreeMap::new();
    for id in AUTOMATION_TARGETS {
        let status = twin_vz::access::automation(id).ok_or_else(none)?;
        automation.insert(id.to_owned(), Automation::from_status(status));
    }
    Ok(Permissions {
        accessibility: twin_vz::access::accessibility().ok_or_else(none)?,
        screen_capture: twin_vz::access::screen_capture().ok_or_else(none)?,
        automation,
        without_picker: None,
    })
}

impl Twins {
    /// What the twin's agent may do on its screen, with what its engine knows of the picker.
    ///
    /// # Errors
    /// `not_found`, `unsupported` without an agent or with one too old to tell, `unreachable`,
    /// `guest`.
    pub fn permissions(&self, name: &str) -> Result<Permissions, Failure> {
        let rec = self.record(name)?;
        let url = rec.agent.as_ref().ok_or_else(|| {
            Failure::new(
                Code::Unsupported,
                format!("{name} has no agent: an attached twin takes one with --agent; an iOS twin runs none"),
            )
        })?;
        let v = call(url, json!({ "op": "permissions" })).map_err(|f| {
            if f.code == Code::Usage && f.message.contains("unknown op") {
                Failure::new(
                    Code::Unsupported,
                    format!("{name}'s agent is older than this twin and cannot tell: put this twin's binary in the guest as /usr/local/bin/twin"),
                )
            } else {
                f
            }
        })?;
        let mut p = Permissions::from_json(&v)?;
        p.without_picker = for_kind(rec.engine).capture_approved(&rec, &self.store.dir(&rec.name));
        Ok(p)
    }
}
