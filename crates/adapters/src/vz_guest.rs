//! Asking a `vz` twin's guest, through its agent, to do what the machine's own buttons do badly:
//! a macOS guest answers the power button with a dialog, so a clean stop asks the agent to shut
//! the system down.

use crate::vz_runner::AGENT_PORT;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::time::Duration;
use twin_vz::Machine;

/// How long the agent has to be reached.
const CONNECT: Duration = Duration::from_secs(5);
/// How long a refusal has to come back: a shutdown that goes ahead often takes the agent with it
/// before `shutdown` returns, so silence means it was accepted.
const REFUSAL: Duration = Duration::from_secs(1);

/// Whether the guest's agent took the request to shut the system down (`sudo -n shutdown -h
/// now`): false without an agent, or when it answered with a failure (no sudo without a
/// password); a shutdown that ends the agent before it answers counts as taken.
pub fn ask_shutdown(machine: &Machine) -> bool {
    let Ok(conn) = machine.connect(AGENT_PORT, CONNECT) else {
        return false;
    };
    let _ = conn.set_read_timeout(Some(REFUSAL));
    let Ok(mut w) = conn.try_clone() else {
        return false;
    };
    let request = json!({
        "id": 1,
        "op": "exec",
        "argv": ["/usr/bin/sudo", "-n", "/sbin/shutdown", "-h", "now"],
        "timeoutMs": 4000,
    });
    if writeln!(w, "{request}").and_then(|()| w.flush()).is_err() {
        return false;
    }
    let mut line = String::new();
    if BufReader::new(conn).read_line(&mut line).is_err() || line.is_empty() {
        return true;
    }
    serde_json::from_str::<Value>(&line)
        .ok()
        .and_then(|v| v.get("exit").and_then(Value::as_i64))
        == Some(0)
}
