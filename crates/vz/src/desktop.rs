//! What the agent inside a Windows guest sees on its own desktop (docs/CONTRACT.md T57, T64): is
//! the user's desktop the one taking input (not the sign-in or a secure prompt), is the taskbar
//! there, which system dialogs (`#32770` windows) are open and whose, and the system's DPI. A
//! wait follows the desktop's own events (windows shown, hidden, destroyed, the input desktop
//! switched), never a timer loop (LS-EVT-1). Elsewhere than Windows it says it cannot.

use crate::VzError;
use std::time::Duration;

/// What is on the desktop now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// The user's desktop takes input: signed in, not locked, no secure prompt.
    pub session: bool,
    /// The taskbar is shown.
    pub desktop: bool,
    /// System dialogs open: title, then the file name of the program that owns it.
    pub dialogs: Vec<(String, String)>,
    /// The system's DPI (96 is 100 %).
    pub dpi: u32,
}

/// What is on the desktop now.
///
/// # Errors
/// Not on Windows.
pub fn seen() -> Result<Seen, VzError> {
    #[cfg(windows)]
    {
        Ok(os::seen())
    }
    #[cfg(not(windows))]
    {
        Err(no())
    }
}

/// Waits up to `within` for `until` to hold of what is seen, looking again at each change of the
/// desktop's windows; answers what was seen last.
///
/// # Errors
/// Not on Windows, or when the desktop's events cannot be heard.
pub fn wait(until: &dyn Fn(&Seen) -> bool, within: Duration) -> Result<Seen, VzError> {
    #[cfg(windows)]
    {
        os::wait(until, within)
    }
    #[cfg(not(windows))]
    {
        let _ = (until, within);
        Err(no())
    }
}

#[cfg(not(windows))]
fn no() -> VzError {
    VzError::new("the desktop is looked at on Windows alone")
}

#[cfg(windows)]
#[path = "desktop_win.rs"]
mod os;
