//! What the `qemu` runner asks of, and tells, a Windows guest's agent (docs/CONTRACT.md T62, T64):
//! where it answers with its token, the token given in answer to its announcement, the clock set
//! from this Mac after a saved state is loaded, and a shutdown asked for.

use crate::agent_client::{self, Endpoint};
use crate::qemu_store;
use serde_json::json;
use std::path::Path;
use std::time::Duration;
use twin_core::code::Failure;
use twin_core::url::AgentUrl;

/// How long the agent may take to answer the runner.
const ANSWER: Duration = Duration::from_secs(10);

/// The agent of the machine in `dir`, forwarded to `port` of this Mac's loopback.
///
/// # Errors
/// `engine` when the machine's token cannot be read.
pub fn endpoint(dir: &Path, port: u16) -> Result<Endpoint, Failure> {
    Ok(Endpoint {
        url: AgentUrl::parse(&format!("tcp://127.0.0.1:{port}"))?,
        token: Some(qemu_store::token(dir)?),
    })
}

/// The line the runner answers an announcement with: the machine's token, so an agent that
/// does not know it yet learns it (T64). None when the machine has no token.
#[must_use]
pub fn announcement_answer(dir: &Path) -> Option<String> {
    qemu_store::token(dir).ok().map(|t| t.hello())
}

/// The program that sets a Windows guest's clock to `unix_ms`, read as the guest's local time.
#[must_use]
pub fn clock_argv(unix_ms: u64) -> Vec<String> {
    let set = format!(
        "Set-Date -Date ([DateTimeOffset]::FromUnixTimeMilliseconds({unix_ms}).LocalDateTime) | Out-Null"
    );
    [
        "powershell",
        "-NoLogo",
        "-NoProfile",
        "-Command",
        set.as_str(),
    ]
    .map(str::to_owned)
    .to_vec()
}

/// Whether the agent answers `ping`; then sets the guest's clock from this Mac's, as a state
/// loaded wakes at the time it was saved (T62).
#[must_use]
pub fn wake(to: &Endpoint) -> bool {
    if agent_client::ask(to, json!({ "op": "ping" }), Some(ANSWER)).is_err() {
        return false;
    }
    let argv = clock_argv(crate::clock::unix_ms());
    let _ = agent_client::ask(to, json!({ "op": "exec", "argv": argv }), Some(ANSWER));
    true
}

/// Asks the agent to shut Windows down; whether it took the request.
#[must_use]
pub fn ask_shutdown(to: &Endpoint) -> bool {
    let req = json!({ "op": "exec", "argv": ["shutdown", "/s", "/t", "0"] });
    agent_client::call(to, req).is_ok()
}

#[cfg(test)]
#[path = "qemu_guest_tests.rs"]
mod tests;
