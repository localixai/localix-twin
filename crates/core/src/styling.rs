//! Picks the styling strategy for a guest OS (docs/CONTRACT.md §5): the one place that names
//! each OS's strategy.

use crate::code::{Code, Failure};
use crate::plan::{OsStyle, Step, build};
use crate::profile::Profile;
use crate::record::Os;
use crate::style_linux::Linux;
use crate::style_macos::Macos;

/// The plan of `profile` on `os`.
///
/// # Errors
/// `unsupported` for a field the OS cannot do, `usage` for a bad value.
pub fn plan(os: Os, profile: &Profile) -> Result<Vec<Step>, Failure> {
    let style: &dyn OsStyle = match os {
        Os::Macos => &Macos,
        Os::Linux => &Linux,
        Os::Android | Os::Ios => {
            return Err(Failure::new(
                Code::Unsupported,
                "styling is for macOS and Linux twins",
            ));
        }
    };
    build(style, profile)
}

#[cfg(test)]
#[path = "styling_tests.rs"]
mod tests;
