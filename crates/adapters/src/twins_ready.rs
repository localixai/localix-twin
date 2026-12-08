//! Waiting for a twin to be ready (docs/CONTRACT.md T57): its engine says how.

use crate::clock;
use crate::engine::for_kind;
use crate::twins::Twins;
use std::time::Duration;
use twin_core::code::Failure;

impl Twins {
    /// Waits until twin `name`'s agent can run a command, and says how long that took. A `vz`
    /// twin's guest announces its agent when it boots; a twin somebody else runs is asked once.
    ///
    /// # Errors
    /// `not_found`; `timeout` when a `vz` guest has not announced itself within `within`; the
    /// agent's failure for an attached twin.
    pub fn wait_ready(&self, name: &str, within: Duration) -> Result<Duration, Failure> {
        let rec = self.record(name)?;
        let start = clock::now();
        for_kind(rec.engine).wait_ready(self, &rec, within)?;
        Ok(clock::now().saturating_duration_since(start))
    }
}
