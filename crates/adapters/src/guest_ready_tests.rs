//! What the desktop shows becomes the contract's `ready` answer; the wait ends on sign-in,
//! taskbar and no dialog, whatever the scale.

use super::{answer, settled, wait};
use serde_json::json;
use twin_vz::desktop::Seen;

fn seen(session: bool, desktop: bool, dialogs: &[(&str, &str)], dpi: u32) -> Seen {
    Seen {
        session,
        desktop,
        dialogs: dialogs
            .iter()
            .map(|(t, o)| ((*t).to_owned(), (*o).to_owned()))
            .collect(),
        dpi,
    }
}

#[test]
fn the_answer_says_what_is_seen_and_the_scale_in_percent() {
    let s = seen(true, false, &[("Windows Update", "explorer.exe")], 192);
    assert_eq!(
        answer(&s).to_json(),
        json!({"session": true, "desktop": false, "scalePercent": 200,
               "dialogs": [{"title": "Windows Update", "owner": "explorer.exe"}]})
    );
    assert_eq!(answer(&seen(true, true, &[], 144)).scale_percent, 150);
}

#[test]
fn the_wait_ends_on_sign_in_taskbar_and_no_dialog_at_any_scale() {
    assert!(settled(&seen(true, true, &[], 96)));
    assert!(!settled(&seen(false, true, &[], 192)));
    assert!(!settled(&seen(true, false, &[], 192)));
    assert!(!settled(&seen(true, true, &[("x", "y.exe")], 192)));
}

#[test]
fn elsewhere_than_windows_ready_is_unsupported() {
    if !cfg!(windows) {
        assert_eq!(wait(Some(1)).unwrap_err().code.as_str(), "unsupported");
    }
}
