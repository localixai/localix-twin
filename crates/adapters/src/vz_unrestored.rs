//! A saved state the framework would not restore (docs/CONTRACT.md T65): kept while the Mac's
//! screen is locked, as it restores once the screen is not; otherwise dropped, so that it does not
//! stop every later start too.

use std::io::Write;
use std::path::Path;
use twin_core::code::{Code, Failure};

/// Removes the state at `state`, which failed to restore with `why`, and says so on stderr; the
/// caller then boots.
///
/// # Errors
/// `engine` when the Mac is `locked`: the state stays.
pub(crate) fn drop_state(
    state: &Path,
    locked: bool,
    why: &twin_vz::VzError,
) -> Result<(), Failure> {
    if locked {
        return Err(Failure::new(
            Code::Engine,
            "this Mac's screen is locked, so the saved state cannot be restored: unlock it and \
             run `twin up` again, or `twin up --fresh` to drop the state and boot",
        ));
    }
    let _ = writeln!(
        std::io::stderr(),
        "twin: the saved state was not restored ({why}); booting instead"
    );
    let _ = std::fs::remove_file(state);
    Ok(())
}

#[cfg(test)]
#[path = "vz_unrestored_tests.rs"]
mod tests;
