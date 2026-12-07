//! Waiting for a twin to be ready (docs/CONTRACT.md T57): its engine says how.

use crate::clock;
use crate::engine::for_kind;
use crate::twins::Twins;
use std::time::Duration;
use twin_core::code::Failure;
use twin_core::ready::AgentReady;

impl Twins {
    /// Waits until twin `name` is ready, and says how long that took and what its agent saw where
    /// it said (T57). A `vz` twin's guest announces its agent when it boots; a `qemu` twin's then
    /// answers `ready`; a twin somebody else runs is asked once.
    ///
    /// # Errors
    /// `not_found`; `timeout` or `guest` as T57 says; the agent's failure for an attached twin.
    pub fn wait_ready(
        &self,
        name: &str,
        within: Duration,
    ) -> Result<(Duration, Option<AgentReady>), Failure> {
        let rec = self.record(name)?;
        let start = clock::now();
        let seen = for_kind(rec.engine).wait_ready(self, &rec, within)?;
        Ok((clock::now().saturating_duration_since(start), seen))
    }
}
