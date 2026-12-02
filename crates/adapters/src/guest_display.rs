//! The guest display's modes (docs/CONTRACT.md T44), for `twin guest display` run inside a macOS
//! guest: read from the OS, the size's mode picked by the core's rule (T42), and set.

use twin_core::code::{Code, Failure};
use twin_core::display::{Mode, pick};

fn mode(r: [usize; 4]) -> Mode {
    let n = |v: usize| u32::try_from(v).unwrap_or(u32::MAX);
    Mode {
        width: n(r[0]),
        height: n(r[1]),
        pixel_width: n(r[2]),
        pixel_height: n(r[3]),
    }
}

fn raw(m: Mode) -> [usize; 4] {
    let n = |v: u32| usize::try_from(v).unwrap_or(usize::MAX);
    [n(m.width), n(m.height), n(m.pixel_width), n(m.pixel_height)]
}

fn unsupported(e: &twin_vz::VzError) -> Failure {
    Failure::new(Code::Unsupported, e.to_string())
}

/// The mode now and every mode the main display offers, each once.
///
/// # Errors
/// `unsupported` without a display to ask.
pub fn read() -> Result<(Mode, Vec<Mode>), Failure> {
    let now = mode(twin_vz::display::current().map_err(|e| unsupported(&e))?);
    let mut all: Vec<Mode> = twin_vz::display::modes()
        .map_err(|e| unsupported(&e))?
        .into_iter()
        .map(mode)
        .collect();
    all.sort_by_key(|m| (m.width, m.height, m.pixel_width, m.pixel_height));
    all.dedup();
    Ok((now, all))
}

/// The mode `width` x `height` points means; made the display's unless `dry_run`.
///
/// # Errors
/// `usage` for a size with no mode, `unsupported` without a display, `engine` when it refuses.
pub fn set(width: u32, height: u32, dry_run: bool) -> Result<Mode, Failure> {
    let (_, all) = read()?;
    let m = pick(&all, width, height)?;
    if !dry_run {
        twin_vz::display::set(raw(m)).map_err(|e| Failure::new(Code::Engine, e.to_string()))?;
    }
    Ok(m)
}
