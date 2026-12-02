//! A recording's tape (T49, T51): while a twin records, what `twin` does on its screen is
//! appended to `record.tape.jsonl` in its folder, one act a line timed by the wall clock. The
//! file exists only while a recording runs, so opening it to append is how an act knows it is
//! filmed; any number of `twin` processes append, each line whole.

use crate::clock;
use crate::twins::Twins;
use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::path::Path;
use twin_core::camera_tape;
use twin_core::code::Failure;
use twin_core::pointer::PointerEvent;
use twin_core::record::Record;

/// The tape's file in a twin's folder.
pub const TAPE: &str = "record.tape.jsonl";

/// The tape of the recording in progress, if one runs, and the screen's size its points are on.
pub(crate) struct Tape {
    file: File,
    screen: (u32, u32),
    /// The buttons held after the last pointer event, to tell a press from a move.
    held: u8,
}

impl Tape {
    /// Writes one act.
    pub(crate) fn put(&mut self, line: &str) {
        let _ = self.file.write_all(format!("{line}\n").as_bytes());
    }

    /// Writes a pointer event sent now: a press when it holds a button the last did not.
    pub(crate) fn pointer(&mut self, e: PointerEvent) {
        let at = clock::unix_ms();
        let pressed = e.mask & !self.held & 0b111 != 0;
        self.held = e.mask;
        let line = if pressed {
            camera_tape::press(at, e.x, e.y, self.screen)
        } else {
            camera_tape::point(at, e.x, e.y, self.screen)
        };
        self.put(&line);
    }
}

/// Starts an empty tape for a recording that begins.
///
/// # Errors
/// `engine` when the twin's folder cannot be written.
pub(crate) fn start(dir: &Path) -> Result<(), Failure> {
    std::fs::write(dir.join(TAPE), b"").map_err(|e| {
        Failure::new(
            twin_core::code::Code::Engine,
            format!("{}: {e}", dir.display()),
        )
    })
}

/// Takes the tape of a recording that ended: its text, the file gone.
pub(crate) fn take(dir: &Path) -> String {
    let path = dir.join(TAPE);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let _ = std::fs::remove_file(&path);
    text
}

impl Twins {
    /// The tape to write `rec`'s acts on, when it is recording.
    pub(crate) fn tape(&mut self, rec: &Record) -> Option<Tape> {
        let dir = self.store.dir(&rec.name);
        let file = OpenOptions::new().append(true).open(dir.join(TAPE)).ok()?;
        let screen = self.session(rec).ok()?.size();
        Some(Tape {
            file,
            screen,
            held: 0,
        })
    }
}
