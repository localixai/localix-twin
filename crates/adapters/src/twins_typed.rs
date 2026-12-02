//! Where typed text appeared in a recording (T51): a frame just before each typing and one just
//! after, compared by `twin_core::typed_area`, so the live camera films the line being typed.

use std::path::Path;
use twin_core::camera::Act;
use twin_core::camera_tape::Acts;
use twin_core::typed_area::{self, Luma};

/// How wide the frames compared to find typed text are: enough to see a line, quick to read.
const STILL_WIDTH: f64 = 756.0;
/// How far around the pointer, in screen pixels, a change is the pointer and not text.
const POINTER_RADIUS: f64 = 40.0;

/// Where the pointer was at `t`, in screen pixels: its last place at or before then.
fn pointer_at(acts: &[Act], t: f64) -> Option<(f64, f64)> {
    acts.iter()
        .filter_map(|a| match *a {
            Act::Point { t: at, x, y } | Act::Press { t: at, x, y } if at <= t => Some((at, x, y)),
            Act::Point { .. } | Act::Press { .. } | Act::Type { .. } => None,
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, x, y)| (x, y))
}

/// Typing shorter than this is a key (Return, a shortcut) or a paste: what it changes is not a
/// line of text, so the camera stays with the pointer.
const MIN_TYPING_MS: f64 = 100.0;

/// When the frame "a moment into" a typing is taken: after its first keys, well before its end.
fn early(t: f64, until: f64) -> f64 {
    t + ((until - t) * 0.3).max(150.0).min((until - t) * 0.6)
}

/// Gives each typing act the line its text appeared in, from frames of the video just before it,
/// a moment into it and just after it (`typed_area::line`): the camera then films the line, not
/// the pointer. A video whose frames cannot be read leaves the acts as they were, and the camera
/// falls back on the pointer.
pub(crate) fn with_typed_areas(video: &Path, acts: &mut Acts) {
    let typing: Vec<(usize, f64, f64)> = acts
        .acts
        .iter()
        .enumerate()
        .filter_map(|(i, a)| match *a {
            Act::Type { t, until, .. } if until - t >= MIN_TYPING_MS => Some((i, t, until)),
            Act::Type { .. } => None,
            Act::Point { .. } | Act::Press { .. } => None,
        })
        .collect();
    if typing.is_empty() {
        return;
    }
    let times: Vec<f64> = typing
        .iter()
        .flat_map(|&(_, t, until)| [(t - 120.0).max(0.0), early(t, until), until + 400.0])
        .collect();
    let Ok(stills) = twin_vz::stills(video, &times, STILL_WIDTH) else {
        return;
    };
    let mut stills = stills.into_iter();
    for (i, t, _) in typing {
        let (Some(Some(before)), Some(Some(mid)), Some(Some(after))) =
            (stills.next(), stills.next(), stills.next())
        else {
            continue;
        };
        #[expect(clippy::cast_precision_loss, reason = "a frame's size, far below 2^52")]
        let (kx, ky) = (
            f64::from(acts.screen.0) / before.width.max(1) as f64,
            f64::from(acts.screen.1) / before.height.max(1) as f64,
        );
        let pointer = pointer_at(&acts.acts, t).map(|(x, y)| (x / kx, y / ky));
        let luma = |s: twin_vz::Still| Luma {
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
        };
        let found = typed_area::line(
            &luma(before),
            &luma(mid),
            &luma(after),
            pointer,
            POINTER_RADIUS / kx,
        );
        if let (Some(area), Some(Act::Type { area: slot, .. })) = (found, acts.acts.get_mut(i)) {
            *slot = Some(area.scaled(kx, ky));
        }
    }
}
