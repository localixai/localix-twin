//! `twin view` (docs/CONTRACT.md T68): a running twin's screen as a live stream on standard output
//! and its input from standard input, for a program that shows the twin. The twin's runner makes
//! the pictures (`viewer`); this process only carries the bytes.

use crate::engine::{TwinState, for_kind};
use crate::twins::Twins;
use crate::view_server;
use std::io::{Read, Write};
use twin_core::code::{Code, Failure};
use twin_core::record::EngineKind;

impl Twins {
    /// Shows the twin on `output` and does what `input` asks, until either ends or the twin does.
    ///
    /// # Errors
    /// `not_found`, `unsupported` for a twin somebody else runs, `engine` for one that does not
    /// run or has no live screen.
    pub fn view(
        &self,
        name: &str,
        input: impl Read + Send + 'static,
        output: impl Write,
    ) -> Result<(), Failure> {
        let (rec, state) = self.show(name)?;
        if rec.engine != EngineKind::Attach && state != TwinState::Running {
            return Err(Failure::new(
                Code::Engine,
                format!("{name} does not run: `twin up {name}` starts it"),
            ));
        }
        twin_vz::prompt();
        let stream = for_kind(rec.engine).view(&rec, &self.store.dir(&rec.name))?;
        view_server::carry(stream, input, output)
    }
}
