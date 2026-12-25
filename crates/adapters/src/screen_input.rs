//! Input to a screen (docs/CONTRACT.md T10-T13): events go no faster than the screen takes them,
//! and typing waits until the app has taken what was sent before it.

use super::Session;
use crate::clock::{now, sleep_until};
use crate::screen_reader::State;
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_core::keys::KeyEvent;
use twin_core::rfb_wire;

/// How long the screen is still once an app has drawn what the input did.
const TAKEN: Duration = Duration::from_millis(250);
/// The longest `input_taken` waits.
const TAKEN_MOST: Duration = Duration::from_secs(2);

impl Session {
    /// Sends client messages (input).
    ///
    /// # Errors
    /// `unreachable` when the connection is gone.
    pub fn send(&self, bytes: &[u8]) -> Result<(), Failure> {
        // A socket takes bytes for a moment after the other side has closed it.
        self.standing()?;
        self.lock().last_input = Some(now());
        self.shared.write(bytes)
    }

    /// Sends key events no faster than this screen takes them (`Keymap::gap_us`) and returns once
    /// the last had its time too, so a click sent next cannot overtake the text (T11).
    ///
    /// # Errors
    /// `unreachable` when the connection is gone.
    pub fn send_keys(&self, events: &[KeyEvent]) -> Result<(), Failure> {
        let gap = Duration::from_micros(self.keymap.gap_us());
        if gap.is_zero() {
            let bytes: Vec<u8> = events
                .iter()
                .flat_map(|e| rfb_wire::key_event(e.down, e.sym))
                .collect();
            return self.send(&bytes);
        }
        // Each gap counts from the event before it, never from the start: a thread that woke late
        // would otherwise send the events it missed in one burst.
        for e in events {
            self.send(&rfb_wire::key_event(e.down, e.sym))?;
            sleep_until(now() + gap);
        }
        self.standing()
    }

    /// Waits until the app has taken the input sent so far: `TAKEN` with neither input nor a
    /// change of the screen, or `TAKEN_MOST` at the longest (a screen that always moves). The
    /// guest having every event is not enough: an app reads keys through its input method and a
    /// click past it, so on a busy Mac a click moved the focus after 20 of 60 delivered keys, and
    /// a key sent right after a click went to the field before it (T11). Screens that take keys
    /// in one piece are left alone.
    ///
    /// # Errors
    /// The connection's failure.
    pub fn input_taken(&self) -> Result<(), Failure> {
        if self.keymap.gap_us() == 0 {
            return self.standing();
        }
        // Counted from the input too: a screen still for a second before a click is not an answer
        // to that click.
        let still_since = |st: &State| st.last_change.max(st.last_input);
        match self.wait_still(TAKEN, now() + TAKEN_MOST, still_since) {
            Err(f) if f.code == Code::Timeout => Ok(()),
            other => other,
        }
    }
}
