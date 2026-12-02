//! Waiting for a twin to be ready: its agent able to run a command, after a boot.

use crate::clock;
use crate::twins::Twins;
use crate::vz_ready;
use std::time::Duration;
use twin_core::code::Failure;
use twin_core::record::EngineKind;

/// How long one command may take on a twin that is already up.
const ASK_MS: u64 = 5_000;

impl Twins {
    /// Waits until twin `name`'s agent can run a command, and says how long that took. A `vz`
    /// twin's guest announces its agent when it boots, and its runner answers on that event; an
    /// agent older than this `twin` is then replaced (`refresh_agent`). A twin somebody else runs
    /// is asked once.
    ///
    /// # Errors
    /// `not_found`; `timeout` when a `vz` guest has not announced itself within `within`; the
    /// agent's failure for an attached twin.
    pub fn wait_ready(&self, name: &str, within: Duration) -> Result<Duration, Failure> {
        let rec = self.record(name)?;
        let start = clock::now();
        if rec.engine == EngineKind::Vz {
            vz_ready::wait(&self.store.dir(&rec.name).join("vm"), within)?;
            self.refresh_agent(name)?;
        } else {
            self.exec(name, &["/usr/bin/true".to_owned()], None, Some(ASK_MS))?;
        }
        Ok(clock::now().saturating_duration_since(start))
    }
}
