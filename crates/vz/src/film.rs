//! Films a recording again through a moving camera (T51): AVFoundation reads the video and puts
//! together the parts of it the film keeps, Core Image crops and scales each frame to where the camera is at that moment, and an export session writes
//! the film. Where the camera goes is decided before (`twin_core::camera`); this only draws it.
//! The frameworks answer on their own queues and are waited on with a deadline, never polled
//! (LS-EVT-1).

use crate::VzError;
use crate::objc::describe;
use crate::record_spec::Film;
use block2::RcBlock;
use objc2::AllocAnyThread;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_av_foundation::{
    AVAsset, AVAssetExportPresetHEVCHighestQuality, AVAssetExportPresetHighestQuality,
    AVAssetExportSession, AVAssetExportSessionStatus, AVAsynchronousCIImageFilteringRequest,
    AVFileTypeMPEG4, AVMutableComposition, AVMutableVideoComposition, AVURLAsset,
};
use objc2_core_foundation::{CGAffineTransform, CGPoint, CGRect, CGSize};
use objc2_core_media::{CMTime, CMTimeRange};
use objc2_foundation::{NSDictionary, NSError, NSNumber, NSString, NSURL};
use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

/// How long making the composition may take.
const COMPOSE: Duration = Duration::from_secs(30);
/// How long the film may take to write: minutes of video at most.
const EXPORT: Duration = Duration::from_secs(30 * 60);

/// A value handed from a framework's queue to the thread waiting for it.
struct Handed<T>(T);

// SAFETY: the composition is made on the framework's queue and from then on used by the one
// thread that waited for it; nothing else holds it.
unsafe impl<T> Send for Handed<T> {}

fn url(path: &std::path::Path) -> Result<Retained<NSURL>, VzError> {
    let text = path
        .to_str()
        .ok_or_else(|| VzError::new(format!("{} is not UTF-8", path.display())))?;
    Ok(NSURL::fileURLWithPath(&NSString::from_str(text)))
}

/// The camera at a frame's time: its crop, scaled from the recording's size to the frame's.
fn crop_at(crops: &[[f64; 4]], fps: f64, t: CMTime, scale: (f64, f64)) -> [f64; 4] {
    #[expect(clippy::cast_precision_loss, reason = "a frame's time, far below 2^52")]
    let secs = t.value as f64 / f64::from(t.timescale.max(1));
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a frame index, clamped to the crops"
    )]
    let i = ((secs * fps).round().max(0.0) as usize).min(crops.len().saturating_sub(1));
    let c = crops.get(i).copied().unwrap_or([0.0, 0.0, 1.0, 1.0]);
    [
        c[0] * scale.0,
        c[1] * scale.1,
        c[2] * scale.0,
        c[3] * scale.1,
    ]
}

/// A Core Image filter's parameters: names and numbers.
fn params(pairs: &[(&str, f64)]) -> Retained<NSDictionary<NSString, AnyObject>> {
    let keys: Vec<Retained<NSString>> = pairs.iter().map(|p| NSString::from_str(p.0)).collect();
    let values: Vec<Retained<NSNumber>> = pairs
        .iter()
        .map(|p| NSNumber::numberWithDouble(p.1))
        .collect();
    let keys: Vec<&NSString> = keys.iter().map(|k| &**k).collect();
    let values: Vec<&AnyObject> = values.iter().map(|v| -> &AnyObject { v }).collect();
    NSDictionary::from_slices(&keys, &values)
}

/// How much to sharpen a picture made `k` times larger: none when it shrinks, up to 0.5 when it
/// doubles, so text the camera came close to stays crisp.
fn sharpness(k: f64) -> f64 {
    ((k - 1.0) * 0.45).clamp(0.0, 0.5)
}

/// The block that draws each frame: the source cropped where the camera is and scaled to the film
/// with Lanczos (a bilinear scale shimmers on text as the camera moves), sharpened a little when
/// the camera is close.
fn applier(job: &Film) -> RcBlock<dyn Fn(NonNull<AVAsynchronousCIImageFilteringRequest>)> {
    let crops = Arc::new(job.crops.clone());
    let fps = f64::from(job.fps.max(1));
    let (vw, vh) = (f64::from(job.video.0.max(1)), f64::from(job.video.1.max(1)));
    let (ow, oh) = (f64::from(job.size.0), f64::from(job.size.1));
    let (lanczos, sharpen) = (
        NSString::from_str("CILanczosScaleTransform"),
        NSString::from_str("CISharpenLuminance"),
    );
    RcBlock::new(move |req: NonNull<AVAsynchronousCIImageFilteringRequest>| {
        // SAFETY: the framework hands a live request for the length of this call.
        let req = unsafe { req.as_ref() };
        // SAFETY: reading the request's frame and its time; the image is the source frame.
        let (src, t) = unsafe { (req.sourceImage(), req.compositionTime()) };
        // SAFETY: reading the image's bounds.
        let ext = unsafe { src.extent() };
        let scale = (ext.size.width / vw, ext.size.height / vh);
        let [x, y, w, h] = crop_at(&crops, fps, t, scale);
        let (kx, ky) = (ow / w.max(1.0), oh / h.max(1.0));
        // Core Image counts y from the bottom.
        let bottom = ext.size.height - (y + h);
        let to_origin = CGAffineTransform {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            tx: -(x - ext.origin.x),
            ty: -(bottom - ext.origin.y),
        };
        let frame = CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(ow, oh));
        let scaled = params(&[("inputScale", ky), ("inputAspectRatio", kx / ky.max(1e-9))]);
        let sharp = sharpness(kx.max(ky));
        // SAFETY: new images from the source, filters by their documented names and parameters;
        // the request takes the result once. The edge is clamped first so Lanczos reads no
        // transparent pixels at the crop's border.
        unsafe {
            let mut out = src
                .imageByClampingToExtent()
                .imageByApplyingTransform(to_origin)
                .imageByApplyingFilter_withInputParameters(&lanczos, &scaled);
            if sharp > 0.0 {
                let p = params(&[("inputSharpness", sharp), ("inputRadius", 1.2)]);
                out = out.imageByApplyingFilter_withInputParameters(&sharpen, &p);
            }
            let out = out.imageByCroppingToRect(frame);
            req.finishWithImage_context(&out, None);
        }
    })
}

/// A time in ms as the time framework wants it, to the microsecond.
fn ms_time(ms: f64) -> Result<CMTime, VzError> {
    if !ms.is_finite() || ms < 0.0 {
        return Err(VzError::new(format!("a time of {ms} ms")));
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a recording's length in microseconds, far below i64::MAX"
    )]
    let us = (ms * 1000.0).round() as i64;
    // SAFETY: making a plain value.
    Ok(unsafe { CMTime::new(us, 1_000_000) })
}

/// The parts of the recording the film is made of, one after another: the cut, put together on
/// the framework's queue part by part.
fn cut(asset: &AVURLAsset, keep: &[(f64, f64)]) -> Result<Retained<AVMutableComposition>, VzError> {
    // SAFETY: a new, empty composition.
    let comp = unsafe { AVMutableComposition::composition() };
    let mut at = 0.0;
    for &(from, to) in keep.iter().filter(|k| k.1 > k.0) {
        let (tx, rx) = mpsc::channel::<Option<String>>();
        let done = RcBlock::new(move |e: *mut NSError| {
            // SAFETY: the framework passes an error or null.
            let _ = tx.send(unsafe { Retained::retain(e) }.map(|e| describe(&e)));
        });
        let range = CMTimeRange {
            start: ms_time(from)?,
            duration: ms_time(to - from)?,
        };
        // SAFETY: inserting a part of a live asset into the composition only this thread holds;
        // the block only sends on a channel.
        unsafe {
            comp.insertTimeRange_ofAsset_atTime_completionHandler(
                range,
                asset,
                ms_time(at)?,
                &done,
            );
        }
        if let Some(e) = rx
            .recv_timeout(COMPOSE)
            .map_err(|_late| VzError::new("a part of the recording was not cut in time"))?
        {
            return Err(VzError::new(e));
        }
        at += to - from;
    }
    Ok(comp)
}

/// The video composition that draws the film, made on the framework's queue.
fn composition(
    asset: &AVAsset,
    job: &Film,
) -> Result<Retained<AVMutableVideoComposition>, VzError> {
    let (tx, rx) = mpsc::channel::<Handed<Result<Retained<AVMutableVideoComposition>, String>>>();
    let done = RcBlock::new(move |c: *mut AVMutableVideoComposition, e: *mut NSError| {
        // SAFETY: the framework passes the composition or the error, each live or null.
        let got = unsafe { Retained::retain(c) }.ok_or_else(|| {
            // SAFETY: as above.
            unsafe { Retained::retain(e) }.map_or_else(|| "no composition".into(), |e| describe(&e))
        });
        let _ = tx.send(Handed(got));
    });
    let apply = applier(job);
    // SAFETY: the asset is live; both blocks are 'static and only send or draw.
    unsafe {
        AVMutableVideoComposition::videoCompositionWithAsset_applyingCIFiltersWithHandler_completionHandler(
            asset, &apply, &done,
        );
    }
    let Handed(got) = rx
        .recv_timeout(COMPOSE)
        .map_err(|_late| VzError::new("the video composition was not made in time"))?;
    let c = got.map_err(VzError::new)?;
    let fps = i32::try_from(job.fps.max(1)).map_err(|e| VzError::new(e.to_string()))?;
    // SAFETY: setting a composition nobody else uses yet.
    unsafe {
        c.setRenderSize(CGSize::new(f64::from(job.size.0), f64::from(job.size.1)));
        c.setFrameDuration(CMTime::new(1, fps));
        // Every frame at that rate, not the recording's own times: a still screen gives few
        // frames, and the camera still moves over it (kCMPersistentTrackID_Invalid is 0).
        c.setSourceTrackIDForFrameTiming(0);
    }
    Ok(c)
}

/// Writes the film; answers its size in bytes.
///
/// # Errors
/// When the recording cannot be read, the composition is refused or the export fails.
pub fn film(job: &Film) -> Result<u64, VzError> {
    if job.crops.is_empty() {
        return Err(VzError::new("the camera has no frames to film"));
    }
    let (input, output) = (url(&job.input)?, url(&job.output)?);
    // SAFETY: an asset over a file; nothing is read until it is asked.
    let source = unsafe { AVURLAsset::URLAssetWithURL_options(&input, None) };
    let asset = cut(&source, &job.keep)?;
    let comp = composition(&asset, job)?;
    // SAFETY: reading framework constants.
    let preset = unsafe {
        if job.hevc {
            AVAssetExportPresetHEVCHighestQuality
        } else {
            AVAssetExportPresetHighestQuality
        }
    };
    // SAFETY: a session over a live asset with a known preset.
    let session = unsafe {
        AVAssetExportSession::initWithAsset_presetName(
            AVAssetExportSession::alloc(),
            &asset,
            preset,
        )
    }
    .ok_or_else(|| VzError::new("this Mac cannot export the recording"))?;
    let (tx, rx) = mpsc::channel::<()>();
    let finished = RcBlock::new(move || {
        let _ = tx.send(());
    });
    // SAFETY: configuring the session before it starts, then starting it once; the block only
    // sends on a channel.
    unsafe {
        session.setOutputURL(Some(&output));
        session.setOutputFileType(AVFileTypeMPEG4);
        session.setVideoComposition(Some(&comp));
        session.exportAsynchronouslyWithCompletionHandler(&finished);
    }
    rx.recv_timeout(EXPORT)
        .map_err(|_late| VzError::new("the film was not written in time"))?;
    // SAFETY: reading the finished session's outcome.
    let (status, error) = unsafe { (session.status(), session.error()) };
    if status != AVAssetExportSessionStatus::Completed {
        return Err(VzError::new(
            error.map_or_else(|| "the export failed".to_owned(), |e| describe(&e)),
        ));
    }
    std::fs::metadata(&job.output)
        .map(|m| m.len())
        .map_err(|e| VzError::new(format!("{}: {e}", job.output.display())))
}
