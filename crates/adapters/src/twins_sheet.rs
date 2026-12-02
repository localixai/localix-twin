//! A contact sheet of a video (T52): frames spread evenly over it, laid out in a grid in one PNG,
//! so an agent sees a recording or a film at a glance without a video player.

use crate::png_file;
use std::path::{Path, PathBuf};
use twin_core::code::{Code, Failure};

/// Tiles across.
const COLUMNS: usize = 4;
/// The gap around and between tiles, in pixels.
const GAP: usize = 8;
/// The background: near black, as every picture of the lab.
const BACKGROUND: [u8; 3] = [17, 17, 18];

/// A contact sheet written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sheet {
    /// Its file.
    pub path: PathBuf,
    /// The time of each tile, ms from the video's start, left to right, top to bottom.
    pub at_ms: Vec<u64>,
    /// Its size in pixels.
    pub size: (u32, u32),
}

/// Where a video's contact sheet goes by default: `<name>-sheet.png` beside it.
#[must_use]
pub fn sheet_path(video: &Path) -> PathBuf {
    let stem = video
        .file_stem()
        .map_or_else(|| "video".into(), |s| s.to_string_lossy().into_owned());
    video.with_file_name(format!("{stem}-sheet.png"))
}

/// Writes `count` frames of `video`, each `tile` pixels wide, as one PNG at `out` (by default
/// beside the video).
///
/// # Errors
/// `usage` for a count outside 1 to 48 or a tile outside 120 to 960 pixels, `not_found` for a
/// video that is not there, `engine` when its frames cannot be read, `unsupported` elsewhere than
/// macOS.
pub fn sheet(
    video: &Path,
    count: usize,
    tile: u32,
    out: Option<PathBuf>,
) -> Result<Sheet, Failure> {
    if !(1..=48).contains(&count) {
        return Err(Failure::usage("count is 1 to 48"));
    }
    if !(120..=960).contains(&tile) {
        return Err(Failure::usage("width is 120 to 960 pixels"));
    }
    if !video.is_file() {
        return Err(Failure::new(
            Code::NotFound,
            format!("no video at {}", video.display()),
        ));
    }
    let ms = twin_vz::duration_ms(video).map_err(|e| failed(&e))?;
    #[expect(
        clippy::cast_precision_loss,
        reason = "a video's length in ms, far below 2^52"
    )]
    let times: Vec<f64> = (0..count)
        .map(|i| (ms as f64) * (i as f64 + 0.5) / (count as f64))
        .collect();
    let stills = twin_vz::stills(video, &times, f64::from(tile)).map_err(|e| failed(&e))?;
    let tiles: Vec<twin_vz::Still> = stills.into_iter().flatten().collect();
    let first = tiles
        .first()
        .ok_or_else(|| Failure::new(Code::Engine, "the video has no frames to show"))?;
    let (tw, th) = (first.width, first.height);
    let cols = COLUMNS.min(tiles.len());
    let rows = tiles.len().div_ceil(cols);
    let (w, h) = (cols * (tw + GAP) + GAP, rows * (th + GAP) + GAP);
    let mut rgb: Vec<u8> = BACKGROUND.iter().copied().cycle().take(w * h * 3).collect();
    for (n, t) in tiles.iter().enumerate() {
        let (left, top) = (GAP + (n % cols) * (tw + GAP), GAP + (n / cols) * (th + GAP));
        for y in 0..t.height.min(th) {
            let from = y * t.width * 3;
            let to = (top + y) * w * 3 + left * 3;
            let len = t.width.min(tw) * 3;
            if let (Some(src), Some(dst)) = (t.rgb.get(from..from + len), rgb.get_mut(to..to + len))
            {
                dst.copy_from_slice(src);
            }
        }
    }
    let size = (
        u32::try_from(w).map_err(|e| Failure::usage(e.to_string()))?,
        u32::try_from(h).map_err(|e| Failure::usage(e.to_string()))?,
    );
    let png = png_file::encode(size.0, size.1, &rgb)?;
    let path = out.unwrap_or_else(|| sheet_path(video));
    std::fs::write(&path, png).map_err(|e| Failure::usage(format!("{}: {e}", path.display())))?;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a time in ms, rounded, far below u64::MAX"
    )]
    let at_ms = times.iter().map(|t| t.round() as u64).collect();
    Ok(Sheet { path, at_ms, size })
}

fn failed(e: &twin_vz::VzError) -> Failure {
    let code = if cfg!(target_os = "macos") {
        Code::Engine
    } else {
        Code::Unsupported
    };
    Failure::new(code, e.to_string())
}
