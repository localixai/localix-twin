//! `twin record` (docs/CONTRACT.md T49, T51, T52): `start` into a folder, `stop`, `status`,
//! `camera` (the live camera's film of a recording), `sheet` (a contact sheet of any video), and
//! `pump`, the process `start` leaves running to stream the video into the file.

use crate::cli::Args;
use crate::commands::{Done, opt_num, out};
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use twin_adapters::twins::Twins;
use twin_adapters::twins_film::{self, Cut, Filmed};
use twin_adapters::twins_record::{Recorded, Status, Stopped};
use twin_adapters::twins_sheet::{self, Sheet};
use twin_core::agent_wire::{Recording, error_answer};
use twin_core::camera::Lens;
use twin_core::code::Failure;

/// Whether this command line is `record …`.
#[must_use]
pub(crate) fn wants(a: &Args) -> bool {
    matches!(a.command.as_slice(), ["record", _])
}

/// The recording `start` asks for, from its flags.
fn recording(a: &Args) -> Result<Recording, Failure> {
    if a.has("--cursor") && a.has("--no-cursor") {
        return Err(Failure::usage("--cursor or --no-cursor, not both"));
    }
    let cursor = a.has("--no-cursor").then_some(false);
    let clicks = a.has("--clicks").then_some(true);
    Recording::new(opt_num(a, "--fps")?, cursor, a.value("--codec"), clicks)
}

/// The live camera's lens, from `--preset`, `--zoom` and `--aspect`.
fn lens(a: &Args) -> Result<Lens, Failure> {
    Lens::pick(
        a.value("--preset"),
        opt_num(a, "--zoom")?,
        a.value("--aspect"),
    )
}

/// Whether a codec's name asks for HEVC.
pub(crate) fn hevc(codec: Option<&str>) -> Result<bool, Failure> {
    match codec.unwrap_or("h264") {
        "h264" => Ok(false),
        "hevc" => Ok(true),
        other => Err(Failure::usage(format!(
            "codec is h264 or hevc, not {other:?}"
        ))),
    }
}

/// A part of a recording from its two ends, either of which may be left out.
pub(crate) fn range(from: Option<u64>, to: Option<u64>) -> Option<(u64, u64)> {
    match (from, to) {
        (None, None) => None,
        (f, t) => Some((f.unwrap_or(0), t.unwrap_or(u64::MAX))),
    }
}

/// A contact sheet as JSON.
pub(crate) fn sheet_json(s: &Sheet) -> Value {
    json!({ "path": s.path.display().to_string(), "width": s.size.0, "height": s.size.1,
            "at": s.at_ms })
}

/// A film as JSON.
pub(crate) fn filmed(f: &Filmed) -> Value {
    json!({ "path": f.path.display().to_string(), "bytes": f.bytes, "frames": f.frames,
            "width": f.size.0, "height": f.size.1 })
}

/// A recording that ended as JSON.
pub(crate) fn stopped(s: &Stopped) -> Value {
    let d = s.done;
    let mut v = json!({ "path": s.path.display().to_string(), "bytes": d.bytes, "ms": d.ms,
                        "frames": d.frames });
    if let Value::Object(m) = &mut v {
        if let Some(a) = &s.acts {
            m.insert("acts".into(), json!(a.display().to_string()));
        }
        if let Some(f) = &s.film {
            m.insert("film".into(), filmed(f));
        }
        if let Some(e) = &s.film_error {
            m.insert("filmError".into(), json!(e));
        }
    }
    v
}

/// A recording that ended, for a person: its file, what it holds and its film.
fn told(s: &Stopped) -> String {
    let d = s.done;
    let mut line = format!(
        "{}: {} frames, {} ms, {} bytes",
        s.path.display(),
        d.frames,
        d.ms,
        d.bytes
    );
    if let Some(f) = &s.film {
        let _ = write!(line, "\nfilm: {}", f.path.display());
    }
    if let Some(e) = &s.film_error {
        let _ = write!(line, "\nno film: {e}");
    }
    line
}

/// The answer of `down` and `rm`: `answer` and `line`, with what became of a recording they
/// had to end first (T49).
pub(crate) fn with_recording(
    mut answer: Value,
    mut line: String,
    recorded: Recorded,
) -> (Value, String) {
    let Some(ended) = recorded else {
        return (answer, line);
    };
    let (key, value) = match ended {
        Ok(s) => {
            let _ = write!(line, "\nrecording ended: {}", told(&s));
            ("recording", stopped(&s))
        }
        Err(f) => {
            let _ = write!(line, "\nthe recording did not end well: {}", f.message);
            ("recordingError", json!(f.message))
        }
    };
    if let Value::Object(m) = &mut answer {
        m.insert(key.into(), value);
    }
    (answer, line)
}

/// Runs it.
///
/// # Errors
/// As the command's operation.
pub(crate) fn run(twins: &Twins, a: &Args) -> Result<Done, Failure> {
    let name = a.at(0);
    match a.command.as_slice() {
        ["record", "start"] => {
            let to = a
                .value("--to")
                .ok_or_else(|| Failure::usage("record start needs --to <dir>"))?;
            let r = recording(a)?;
            let camera =
                a.has("--camera") || a.value("--zoom").is_some() || a.value("--aspect").is_some();
            let lens = camera.then(|| lens(a)).transpose()?;
            let s = twins.record_start(name, Path::new(to), r, lens)?;
            let path = s.path.display().to_string();
            out(
                json!({ "path": path, "pid": s.pid }),
                format!("recording into {path}"),
            )
        }
        ["record", "stop"] => {
            let s = twins.record_stop(name)?;
            out(stopped(&s), told(&s))
        }
        ["record", "status"] => match twins.record_status(name)? {
            Status::Idle => out(json!({ "recording": false }), "not recording"),
            Status::Recording { path, bytes, ms } => {
                let path = path.display().to_string();
                out(
                    json!({ "recording": true, "path": path, "bytes": bytes, "ms": ms }),
                    format!("recording into {path}: {bytes} bytes, {ms} ms"),
                )
            }
        },
        ["record", "camera"] => {
            let cut = Cut {
                lens: lens(a)?,
                hevc: hevc(a.value("--codec"))?,
                range: range(opt_num(a, "--from")?, opt_num(a, "--to")?),
                out: a.value("--out").map(PathBuf::from),
                keep_pauses: a.has("--keep-pauses"),
            };
            let f = twins_film::film(Path::new(a.at(0)), &cut)?;
            let text = format!("film: {}", f.path.display());
            out(filmed(&f), text)
        }
        ["record", "sheet"] => {
            let s = twins_sheet::sheet(
                Path::new(a.at(0)),
                opt_num(a, "--count")?.unwrap_or(12),
                opt_num(a, "--width")?.unwrap_or(320),
                a.value("--out").map(PathBuf::from),
            )?;
            let text = format!("sheet: {}", s.path.display());
            out(sheet_json(&s), text)
        }
        ["record", "pump"] => Ok(pump(twins, a)),
        _ => Err(Failure::usage(
            "record start, stop, status, camera or sheet",
        )),
    }
}

/// The pump: its first line on standard output is `ready` once the file holds bytes, or the
/// failure as an answer; `start` reads that one line.
fn pump(twins: &Twins, a: &Args) -> Done {
    let mut stdout = std::io::stdout();
    match twins.record_pump(a.at(0), Path::new(a.at(1)), a.at(2), a.at(3), &mut stdout) {
        Ok(_) => Done::Exited(0),
        Err(f) => {
            let _ = writeln!(stdout, "{}", error_answer(&Value::Null, &f));
            Done::Exited(1)
        }
    }
}
