//! The wall clock of a resumed macOS twin (docs/CONTRACT.md T65): the machine wakes with the time
//! it was saved at and corrects itself a second or two later, so `up --wait` sets it first and
//! the first command already sees today.

use crate::clock;
use crate::twins::Twins;
use crate::twins_agent::ShRequest;

/// How far the guest's clock may be off, in seconds, before it is set: whole seconds are sent,
/// so a clock that is right is left to the guest's own finer time.
const OFF: u64 = 2;

/// The guest's command that sets its clock to `unix` seconds when it is off by [`OFF`] or more.
fn command(unix: u64) -> String {
    format!("d=$(( {unix} - $(date +%s) )); [ ${{d#-}} -lt {OFF} ] || date -f %s {unix}")
}

/// Sets the clock of twin `name` from this Mac's. Best effort: a guest whose user may not become
/// root still corrects itself, only later, and is ready all the same.
pub(crate) fn set(twins: &Twins, name: &str) {
    let req = ShRequest {
        command: &command(clock::unix_now()),
        sudo: true,
        timeout_ms: Some(5_000),
        ..ShRequest::default()
    };
    let _ = twins.sh(name, &req, None, &mut |_, _| {});
}

#[cfg(test)]
mod tests {
    use super::command;
    use std::process::Command;

    /// Runs the command with a `date` that says `guest` and prints what it is asked to set.
    fn asked(guest: u64, host: u64) -> String {
        let fake = format!("date() {{ [ \"$1\" = +%s ] && echo {guest} || echo \"set $3\"; }}; ");
        let out = Command::new("/bin/sh")
            .args(["-c", &(fake + &command(host))])
            .output()
            .expect("sh runs");
        assert!(out.status.success(), "{out:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    #[test]
    fn a_clock_that_is_off_either_way_is_set_and_a_right_one_is_left() {
        assert_eq!(asked(1_000, 19_000), "set 19000");
        assert_eq!(asked(19_000, 1_000), "set 1000");
        assert_eq!(asked(19_000, 19_000), "");
        assert_eq!(asked(19_001, 19_000), "");
    }
}
