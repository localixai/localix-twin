//! A guest's agent kept as new as this `twin` (T53): a twin made from an image prepared by an
//! older `twin` carries that older agent, which does not know the newer ops (recording, for one).
//! On `up --wait` and before a recording, the agent is asked its protocol; an older one is
//! replaced by this `twin`, signed as the agent (`ai.localix.twin`, which its permissions are
//! granted to, so they stay), and started again, the new agent's announcement awaited as at boot.

use crate::twins::Twins;
use crate::twins_agent::agent;
use crate::{agent_client, twins_prepare, vz_ready};
use serde_json::{Value, json};
use std::time::Duration;
use twin_core::agent_wire::PROTOCOL;
use twin_core::code::{Code, Failure};
use twin_core::record::{EngineKind, Os};
use twin_core::shell::Stream;

/// Where the new agent is put in the guest before it is moved into place.
const STAGED: &str = "/tmp/twin-agent.new";
/// Moves the new agent into place and starts it again a moment later, after this command has
/// answered: the agent running it is the one being replaced.
/// The service that posts "App Background Activity" on noticing a new agent is turned off for the
/// next sessions; it cannot be stopped in this one, so its alert is closed (`CLOSE_ALERTS`).
const SWAP: &str = "launchctl disable gui/$(id -u)/com.apple.backgroundtaskmanagement.agent; \
    sudo install -m 755 /tmp/twin-agent.new /usr/local/bin/twin && \
    rm -f /tmp/twin-agent.new && \
    nohup sh -c \"sleep 1; launchctl kickstart -k gui/$(id -u)/ai.localix.twin.agent\" \
    >/dev/null 2>&1 &";
/// Closes every notification alert on the screen through its own Close action (the agent may
/// drive System Events): an alert stays until closed, and would be in every recording.
const CLOSE_ALERTS: &str = r#"on sweep(e)
	set n to 0
	tell application "System Events"
		try
			if subrole of e is "AXNotificationCenterAlert" then
				repeat with a in (actions of e)
					if name of a contains "Close" then
						perform a
						return 1
					end if
				end repeat
			end if
		end try
		try
			repeat with c in (UI elements of e)
				set n to n + (my sweep(c))
			end repeat
		end try
	end tell
	return n
end sweep
tell application "System Events" to set ws to windows of process "NotificationCenter"
set n to 0
repeat with w in ws
	set n to n + (my sweep(w))
end repeat
return n"#;
/// How long closing the alerts may take.
const CLOSE_MS: u64 = 10_000;
/// How long the new agent may take to announce itself.
const RESTART: Duration = Duration::from_secs(30);

impl Twins {
    /// The protocol of twin `name`'s agent: 1 for an agent that does not say.
    fn agent_protocol(&self, name: &str) -> Result<u64, Failure> {
        let rec = self.record(name)?;
        let v = agent_client::call(agent(&rec)?, json!({ "op": "ping" }))?;
        Ok(v.get("protocol").and_then(Value::as_u64).unwrap_or(1))
    }

    /// Closes the notification alerts on twin `name`'s screen, so a recording starts clean: a
    /// macOS twin this `twin` runs (`vz`), whose agent may drive System Events; any other twin
    /// is left as it is.
    pub fn close_alerts(&self, name: &str) {
        match self.record(name) {
            Ok(r) if r.engine == EngineKind::Vz && r.os == Os::Macos => {}
            Ok(_) | Err(_) => return,
        }
        let argv = ["osascript", "-e", CLOSE_ALERTS].map(str::to_owned);
        let _ = self.exec(name, &argv, None, Some(CLOSE_MS));
    }

    /// Replaces twin `name`'s agent with this `twin` when it is older; whether it did. Only a
    /// macOS guest this `twin` runs (`vz`) has its agent replaced; any other is left as it is.
    ///
    /// # Errors
    /// As the agent's operations; `engine` when the new agent does not come up as new.
    pub fn refresh_agent(&self, name: &str) -> Result<bool, Failure> {
        let rec = self.record(name)?;
        if rec.engine != EngineKind::Vz || rec.os != Os::Macos {
            return Ok(false);
        }
        if self.agent_protocol(name)? >= PROTOCOL {
            return Ok(false);
        }
        let staged = std::env::temp_dir().join(format!("twin-agent-{}", std::process::id()));
        twins_prepare::signed_agent(&staged)?;
        let bytes = std::fs::read(&staged);
        let _ = std::fs::remove_file(&staged);
        let bytes = bytes.map_err(|e| Failure::new(Code::Engine, format!("the new agent: {e}")))?;
        self.put_data(name, &bytes, STAGED)?;
        let vm = self.store.dir(&rec.name).join("vm");
        vz_ready::unready(&vm)?;
        let req = crate::twins_agent::ShRequest {
            command: SWAP,
            cwd: None,
            env: std::collections::BTreeMap::new(),
            sudo: false,
            timeout_ms: Some(30_000),
        };
        let mut sink = |_: Stream, _: &[u8]| {};
        let (code, _) = self.sh(name, &req, None, &mut sink)?;
        if code != 0 {
            return Err(Failure::new(
                Code::Engine,
                format!("the new agent could not be put in place (exit {code})"),
            ));
        }
        vz_ready::wait(&vm, RESTART)?;
        if self.agent_protocol(name)? < PROTOCOL {
            return Err(Failure::new(
                Code::Engine,
                "the guest's agent was replaced but answers as the old one",
            ));
        }
        self.close_alerts(name);
        Ok(true)
    }
}
