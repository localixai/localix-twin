//! The live camera at the edge (T49, T51): the acts file a recording leaves beside its video when
//! it ends, and the film made from the two, the camera's path decided by `twin_core::camera` and
//! each frame drawn by `twin_vz::film`.

use crate::{tape, twins_typed};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use twin_core::camera::Lens;
use twin_core::camera_path;
use twin_core::camera_tape;
use twin_core::code::{Code, Failure};
use twin_core::video_wire::VideoDone;

/// A film made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filmed {
    /// The film.
    pub path: PathBuf,
    /// Its size in bytes.
    pub bytes: u64,
    /// Its frames.
    pub frames: u64,
    /// Its width and height.
    pub size: (u32, u32),
}

fn beside(video: &Path, suffix: &str) -> PathBuf {
    let stem = video
        .file_stem()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    video.with_file_name(format!("{stem}{suffix}"))
}

/// The acts file beside a video: `<name>.acts.json`.
#[must_use]
pub fn acts_path(video: &Path) -> PathBuf {
    beside(video, ".acts.json")
}

/// The film beside a video: `<name>-camera.mp4`.
#[must_use]
pub fn film_path(video: &Path) -> PathBuf {
    beside(video, "-camera.mp4")
}

/// Writes the acts file of a recording that ended: the tape in the twin's folder `dir`, timed
/// from `first` (the wall time its first frame was written, in ms).
///
/// # Errors
/// `usage` when the file cannot be written beside the video.
pub(crate) fn write_acts(
    dir: &Path,
    video: &Path,
    done: VideoDone,
    first: u64,
    fps: u32,
) -> Result<PathBuf, Failure> {
    let v = camera_tape::acts_file(
        &tape::take(dir),
        first,
        (done.width, done.height),
        done.ms,
        fps,
    );
    let path = acts_path(video);
    std::fs::write(&path, v.to_string())
        .map_err(|e| Failure::usage(format!("{}: {e}", path.display())))?;
    Ok(path)
}

/// What a recording that ended left, as the pump writes it down: the video, its acts file and,
/// when `lens` asks for one, the film or why there is none.
pub(crate) fn ended(
    dir: &Path,
    video: &Path,
    d: VideoDone,
    first: u64,
    fps: u32,
    lens: Option<Lens>,
) -> Value {
    let mut v = Map::new();
    v.insert("path".into(), json!(video));
    v.insert("bytes".into(), json!(d.bytes));
    v.insert("ms".into(), json!(d.ms));
    v.insert("frames".into(), json!(d.frames));
    let acts = write_acts(dir, video, d, first, fps);
    if let Ok(a) = &acts {
        v.insert("acts".into(), json!(a));
    }
    let made = match (lens, acts) {
        (Some(lens), Ok(_)) => Some(film(video, &Cut::whole(lens))),
        (Some(_), Err(f)) => Some(Err(f)),
        (None, _) => None,
    };
    match made {
        Some(Ok(f)) => {
            v.insert(
                "film".into(),
                json!({ "path": f.path, "bytes": f.bytes, "frames": f.frames,
                        "width": f.size.0, "height": f.size.1 }),
            );
        }
        Some(Err(f)) => {
            v.insert("filmError".into(), json!(f.message));
        }
        None => {}
    }
    Value::Object(v)
}

fn failed(e: &twin_vz::VzError) -> Failure {
    let code = if cfg!(target_os = "macos") {
        Code::Engine
    } else {
        Code::Unsupported
    };
    Failure::new(code, e.to_string())
}

/// How many of `count` frames at `fps` fall in `range` (ms), all of them when none.
fn frames_in(count: usize, fps: u32, range: Option<(u64, u64)>) -> u64 {
    let all = u64::try_from(count).unwrap_or(u64::MAX);
    let Some((from, to)) = range else {
        return all;
    };
    let fps = u64::from(fps.max(1));
    (0..all)
        .filter(|i| (from..to).contains(&(i.saturating_mul(1000) / fps)))
        .count()
        .try_into()
        .unwrap_or(u64::MAX)
}

/// How to film a recording: the lens, the codec, which part and where to.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    /// The camera.
    pub lens: Lens,
    /// HEVC instead of H.264.
    pub hevc: bool,
    /// Only this part, ms from the recording's start; all of it when none.
    pub range: Option<(u64, u64)>,
    /// The film's file; `<name>-camera.mp4` beside the recording when none.
    pub out: Option<PathBuf>,
}

impl Cut {
    /// All of a recording through `lens`, H.264, beside it.
    #[must_use]
    pub const fn whole(lens: Lens) -> Self {
        Self {
            lens,
            hevc: false,
            range: None,
            out: None,
        }
    }
}

/// Films a recording through the live camera into `cut.out`, `<name>-camera.mp4` beside it by
/// default, replacing an earlier film; only `cut.range` of it when given.
///
/// # Errors
/// `not_found` for a video or acts file that is not there, `usage` for an acts file it cannot
/// read or a range that ends before it starts, `engine` when the film cannot be written,
/// `unsupported` elsewhere than macOS.
pub fn film(video: &Path, cut: &Cut) -> Result<Filmed, Failure> {
    let (lens, hevc) = (cut.lens, cut.hevc);
    if let Some((from, to)) = cut.range
        && to <= from
    {
        return Err(Failure::usage("--to comes after --from"));
    }
    if !video.is_file() {
        return Err(Failure::new(
            Code::NotFound,
            format!("no video at {}", video.display()),
        ));
    }
    let acts_file = acts_path(video);
    let text = std::fs::read(&acts_file).map_err(|e| {
        Failure::new(
            Code::NotFound,
            format!(
                "{}: {e}; only a recording made by twin can be filmed",
                acts_file.display()
            ),
        )
    })?;
    let v = serde_json::from_slice(&text)
        .map_err(|e| Failure::usage(format!("{}: {e}", acts_file.display())))?;
    let mut acts = camera_tape::read(&v)?;
    twins_typed::with_typed_areas(video, &mut acts);
    let crops = camera_path::path(&acts.acts, lens, acts.video, acts.screen, acts.ms, acts.fps);
    let size = lens.out_size(acts.video.0, acts.video.1);
    let out = cut.out.clone().unwrap_or_else(|| film_path(video));
    let partial = out.with_extension("partial.mp4");
    let _ = std::fs::remove_file(&partial);
    let job = twin_vz::Film {
        input: video.to_path_buf(),
        output: partial.clone(),
        size,
        video: acts.video,
        fps: acts.fps,
        hevc,
        crops: crops.iter().map(|c| [c.x, c.y, c.w, c.h]).collect(),
        range: cut.range,
    };
    let bytes = twin_vz::film(&job).map_err(|e| failed(&e))?;
    std::fs::rename(&partial, &out)
        .map_err(|e| Failure::usage(format!("{}: {e}", out.display())))?;
    Ok(Filmed {
        path: out,
        bytes,
        frames: frames_in(crops.len(), acts.fps, cut.range),
        size,
    })
}

#[cfg(test)]
#[path = "twins_film_tests.rs"]
mod tests;
