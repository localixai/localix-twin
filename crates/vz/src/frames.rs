//! Single frames of a recording (T51, T52): AVFoundation picks the frame at a time exactly, scaled
//! down to a width, and its pixels are read as red, green, blue. The live camera compares two of
//! them to see where typed text appeared; a contact sheet shows several at a glance. The framework answers on its own
//! queue and is waited on with a deadline, never polled (LS-EVT-1).

use crate::VzError;
use crate::objc::describe;
use crate::record_spec::Still;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2_av_foundation::{AVAssetImageGenerator, AVURLAsset};
use objc2_core_foundation::CGSize;
use objc2_core_graphics::{CGBitmapInfo, CGDataProvider, CGImage, CGImageAlphaInfo};
use objc2_core_media::CMTime;
use objc2_foundation::{NSError, NSString, NSURL};
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

/// How long one frame may take to come.
const FRAME: Duration = Duration::from_secs(20);

/// Where red, green and blue sit in a 32-bit pixel, from how the picture says it is laid out.
fn channels(info: CGBitmapInfo) -> [usize; 3] {
    let alpha = info.0 & 0x1f;
    let first = alpha == CGImageAlphaInfo::PremultipliedFirst.0
        || alpha == CGImageAlphaInfo::First.0
        || alpha == CGImageAlphaInfo::NoneSkipFirst.0;
    let little = info.0 & 0x7000 == 0x2000;
    match (little, first) {
        (false, true) => [1, 2, 3],
        (false, false) => [0, 1, 2],
        (true, true) => [2, 1, 0],
        (true, false) => [3, 2, 1],
    }
}

/// A picture's pixels as red, green, blue.
fn rgb(image: &CGImage) -> Result<Still, VzError> {
    let (width, height) = (CGImage::width(Some(image)), CGImage::height(Some(image)));
    let (row, bits) = (
        CGImage::bytes_per_row(Some(image)),
        CGImage::bits_per_pixel(Some(image)),
    );
    if bits != 32 {
        return Err(VzError::new(format!("a frame of {bits} bits a pixel")));
    }
    let [r, g, b] = channels(CGImage::bitmap_info(Some(image)));
    let data = CGImage::data_provider(Some(image))
        .and_then(|p| CGDataProvider::data(Some(&p)))
        .ok_or_else(|| VzError::new("a frame without pixels"))?
        .to_vec();
    let mut out = Vec::with_capacity(width * height * 3);
    for y in 0..height {
        for x in 0..width {
            let at = y * row + x * 4;
            let px = data
                .get(at..at + 4)
                .ok_or_else(|| VzError::new("a frame shorter than its size"))?;
            for i in [r, g, b] {
                out.push(px.get(i).copied().unwrap_or(0));
            }
        }
    }
    Ok(Still {
        width,
        height,
        rgb: out,
    })
}

/// How long `video` is, in ms.
///
/// # Errors
/// When the video cannot be read.
pub fn duration_ms(video: &Path) -> Result<u64, VzError> {
    let url = file_url(video)?;
    // SAFETY: an asset over a file; its duration is read once, synchronously as the asset loads.
    let d = unsafe { AVURLAsset::URLAssetWithURL_options(&url, None).duration() };
    if d.timescale <= 0 || d.value < 0 {
        return Err(VzError::new(format!("{} has no length", video.display())));
    }
    let ms = i128::from(d.value) * 1000 / i128::from(d.timescale);
    u64::try_from(ms).map_err(|e| VzError::new(e.to_string()))
}

fn file_url(video: &Path) -> Result<Retained<NSURL>, VzError> {
    let text = video
        .to_str()
        .ok_or_else(|| VzError::new(format!("{} is not UTF-8", video.display())))?;
    Ok(NSURL::fileURLWithPath(&NSString::from_str(text)))
}

/// The frames of `video` at each of `at_ms`, at most `max_width` pixels across; none where the
/// video has no frame then.
///
/// # Errors
/// When the video cannot be read or a frame does not come in time.
pub fn stills(video: &Path, at_ms: &[f64], max_width: f64) -> Result<Vec<Option<Still>>, VzError> {
    let url = file_url(video)?;
    // SAFETY: an asset over a file and a generator over it, set before any frame is asked: exact
    // times, scaled down to a width.
    let generator = unsafe {
        let asset = AVURLAsset::URLAssetWithURL_options(&url, None);
        let g = AVAssetImageGenerator::assetImageGeneratorWithAsset(&asset);
        g.setRequestedTimeToleranceBefore(CMTime::new(0, 600));
        g.setRequestedTimeToleranceAfter(CMTime::new(0, 600));
        g.setMaximumSize(CGSize::new(max_width, 0.0));
        g
    };
    at_ms.iter().map(|&ms| one(&generator, ms)).collect()
}

/// The frame at `ms`, or none when the video has none there.
fn one(generator: &Retained<AVAssetImageGenerator>, ms: f64) -> Result<Option<Still>, VzError> {
    let (tx, rx) = mpsc::channel::<Result<Option<Still>, String>>();
    let done = RcBlock::new(move |image: *mut CGImage, _at: CMTime, e: *mut NSError| {
        // SAFETY: the framework passes the image or the error for the length of this call, each
        // live or null; the image is read here and not kept.
        let got = match unsafe { image.as_ref() } {
            Some(image) => rgb(image).map(Some).map_err(|e| e.to_string()),
            // SAFETY: as above.
            None => match unsafe { Retained::retain(e) } {
                Some(e) => Err(describe(&e)),
                None => Ok(None),
            },
        };
        let _ = tx.send(got);
    });
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a time in ms, rounded, far below i64::MAX"
    )]
    let ms = ms.max(0.0).round() as i64;
    // SAFETY: a time in ms; the generator is live; the block only reads the image and sends.
    unsafe {
        let at = CMTime::new(ms, 1000);
        generator.generateCGImageAsynchronouslyForTime_completionHandler(at, &done);
    }
    let got = rx
        .recv_timeout(FRAME)
        .map_err(|_late| VzError::new("a frame of the recording did not come in time"))?;
    // A time past the video's end is an error from the framework, and no frame for the camera.
    Ok(got.ok().flatten())
}
