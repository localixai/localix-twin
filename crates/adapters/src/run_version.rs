//! Which `twin` runs a machine (docs/CONTRACT.md T70): its runner writes its version beside the run's
//! record, with its process, so what another runner left there is never taken for this one's. A
//! `twin` up to 0.3.0 writes none. It is a file of its own, as an older `twin` reads the record
//! strictly.

use std::fs;
use std::path::Path;

/// The file in `vm/`: `<pid> <version>`.
const FILE: &str = "run.version";

/// This `twin`.
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Notes that the runner `pid` of the machine in `dir` is this `twin`. Best effort: without it the
/// machine is taken for an older one's, and a restart is offered that it does not need.
pub(crate) fn note(dir: &Path, pid: i32) {
    let _ = fs::write(dir.join(FILE), format!("{pid} {VERSION}\n"));
}

/// Forgets it: the runner lets the machine go.
pub(crate) fn forget(dir: &Path) {
    let _ = fs::remove_file(dir.join(FILE));
}

/// The version of the `twin` whose runner `pid` holds the machine in `dir`, when it said one.
pub(crate) fn of(dir: &Path, pid: i32) -> Option<String> {
    let said = fs::read_to_string(dir.join(FILE)).ok()?;
    let (runner, version) = said.trim().split_once(' ')?;
    (runner.parse() == Ok(pid)).then(|| version.to_owned())
}
