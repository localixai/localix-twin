//! Everything known about the twins, for `list` and `show` (docs/CONTRACT.md T6, T7, T40): the
//! record, the state and, from its engine, the machine.

use crate::engine::for_kind;
use crate::twins::Twins;
use twin_core::code::Failure;
use twin_core::details::{Details, Row};
use twin_core::record::Record;

impl Twins {
    fn details_of(&self, r: Record, look: bool) -> Details {
        let engine = for_kind(r.engine);
        let dir = self.store.dir(&r.name);
        Details {
            state: engine.state(&r, &dir, look).as_str(),
            machine: engine.machine(&r, &dir),
            record: r,
        }
    }

    /// Every twin with its details, sorted by name; one whose record cannot be read says why.
    ///
    /// # Errors
    /// `engine` when the store cannot be read.
    pub fn all_details(&self) -> Result<Vec<Row>, Failure> {
        Ok(self
            .store
            .list()?
            .into_iter()
            .map(|r| r.map(|r| self.details_of(r, false)))
            .collect())
    }

    /// One twin's details; its screen is probed when its engine knows no better.
    ///
    /// # Errors
    /// `not_found`.
    pub fn details(&self, name: &str) -> Result<Details, Failure> {
        let r = self.record(name)?;
        Ok(self.details_of(r, true))
    }
}
