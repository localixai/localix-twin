//! Whether a recording's screen stood still (T51): small frames of it every `STEP_MS`, each
//! compared with the next by `twin_core::camera_edit::still`, so the film can cut down the dead
//! time between acts without cutting an app that was opening or a page that was loading.

use std::path::Path;
use twin_core::camera_edit;
use twin_core::typed_area::Luma;

/// How far apart the frames compared are.
pub const STEP_MS: f64 = 250.0;
/// How wide they are: enough to see a window move, quick to read.
const WIDTH: f64 = 256.0;

/// A frame as grey.
pub(crate) fn luma(s: twin_vz::Still) -> Luma {
    Luma {
        width: s.width,
        height: s.height,
        px: s
            .rgb
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| {
                let sum: u16 = p.iter().map(|&c| u16::from(c)).sum();
                u8::try_from(sum / 3).unwrap_or(u8::MAX)
            })
            .collect(),
    }
}

/// For each `STEP_MS` of a recording `ms` long, whether its screen stood still; none when its
/// frames cannot be read, and then nothing is cut.
pub(crate) fn still(video: &Path, ms: f64) -> Option<Vec<bool>> {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a count of steps, positive and small"
    )]
    let steps = (ms / STEP_MS).floor().max(0.0) as usize;
    #[expect(clippy::cast_precision_loss, reason = "a step index, far below 2^52")]
    let times: Vec<f64> = (0..=steps).map(|i| (i as f64 * STEP_MS).min(ms)).collect();
    let frames: Vec<Option<Luma>> = twin_vz::stills(video, &times, WIDTH)
        .ok()?
        .into_iter()
        .map(|s| s.map(luma))
        .collect();
    Some(
        frames
            .windows(2)
            .map(|w| match w {
                [Some(a), Some(b)] => camera_edit::still(a, b),
                _ => false,
            })
            .collect(),
    )
}
