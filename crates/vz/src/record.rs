//! Records the main display (T49, T50): ScreenCaptureKit hands frames to an AVAssetWriter that
//! encodes them into fragmented MP4, each segment passed to the sink as soon as it is made, so the
//! file grows as the recording goes and one cut off still plays. The recording lives on its own
//! thread from start to stop; the frameworks answer on their own queues and are waited on with a
//! deadline, never polled (LS-EVT-1).

use crate::VzError;
use crate::objc::describe;
use crate::record_objc::{Output, Progress, REPEAT_MS, Segments, writer_error};
use crate::record_spec::{Codec, RecordSpec, RecordStats, Sink};
use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::AllocAnyThread;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2_av_foundation::{
    AVAssetWriter, AVAssetWriterInput, AVAssetWriterStatus, AVFileTypeProfileMPEG4AppleHLS,
    AVMediaTypeVideo, AVVideoAverageBitRateKey, AVVideoCodecKey, AVVideoCodecTypeH264,
    AVVideoCodecTypeHEVC, AVVideoCompressionPropertiesKey, AVVideoExpectedSourceFrameRateKey,
    AVVideoHeightKey, AVVideoMaxKeyFrameIntervalKey, AVVideoWidthKey,
};
use objc2_core_media::CMTime;
use objc2_foundation::{NSArray, NSDictionary, NSError, NSNumber, NSObject, NSString};
use objc2_screen_capture_kit::{
    SCContentFilter, SCDisplay, SCShareableContent, SCStream, SCStreamConfiguration,
    SCStreamOutputType,
};
use objc2_uniform_type_identifiers::UTTypeMPEG4Movie;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

/// How long a framework may take to answer a start, a stop or a finish.
pub(crate) const ANSWER: Duration = Duration::from_secs(15);
/// A segment's length: how often the file grows.
const SEGMENT_SECONDS: i64 = 1;
/// `kCVPixelFormatType_32BGRA`, what the encoder takes without a conversion.
const BGRA: u32 = 0x4247_5241;

/// A recording in progress; [`Recording::stop`] ends it, dropping it ends it too.
pub struct Recording {
    stop: Sender<()>,
    thread: Option<JoinHandle<Result<RecordStats, VzError>>>,
}

impl Recording {
    /// Ends the recording once the last segment has gone to the sink.
    ///
    /// # Errors
    /// When the capture or the encoder failed, or no frame ever came.
    pub fn stop(mut self) -> Result<RecordStats, VzError> {
        let _ = self.stop.send(());
        self.thread.take().map_or_else(
            || Err(VzError::new("the recording already ended")),
            |t| {
                t.join()
                    .unwrap_or_else(|_| Err(VzError::new("the recorder failed")))
            },
        )
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        let _ = self.stop.send(());
    }
}

/// Starts recording the main display; returns once the capture runs.
///
/// # Errors
/// When the screen cannot be captured here (no permission, no display) or the encoder refuses.
pub fn record(spec: RecordSpec, sink: Sink) -> Result<Recording, VzError> {
    let (ready_tx, ready_rx) = mpsc::channel();
    let (stop_tx, stop_rx) = mpsc::channel();
    let thread = std::thread::Builder::new()
        .name("twin-record".into())
        .spawn(move || run(spec, sink, &ready_tx, &stop_rx))
        .map_err(|e| VzError::new(format!("cannot start the recorder: {e}")))?;
    if ready_rx.recv().is_ok() {
        return Ok(Recording {
            stop: stop_tx,
            thread: Some(thread),
        });
    }
    Err(match thread.join() {
        Ok(Err(e)) => e,
        Ok(Ok(_)) | Err(_) => VzError::new("the recorder stopped before it started"),
    })
}

fn run(
    spec: RecordSpec,
    sink: Sink,
    ready: &Sender<()>,
    stop: &Receiver<()>,
) -> Result<RecordStats, VzError> {
    let display = main_display()?.0;
    // SAFETY: a filter over one display, excluding no window.
    let filter = unsafe {
        SCContentFilter::initWithDisplay_excludingWindows(
            SCContentFilter::alloc(),
            &display,
            &NSArray::new(),
        )
    };
    let (width, height) = pixels(&display, &filter)?;
    let config = configure(spec, width, height)?;
    let segments = Segments::new(sink);
    let (writer, input) = writer(spec, width, height, &segments)?;
    let output = Output::new(writer.clone(), input.clone(), segments.clone());
    // SAFETY: a stream over the filter and configuration made above, with no delegate.
    let stream = unsafe {
        SCStream::initWithFilter_configuration_delegate(SCStream::alloc(), &filter, &config, None)
    };
    let queue = DispatchQueue::new("ai.localix.twin.record", None);
    // SAFETY: the output and the queue outlive the stream: all three live until this function ends.
    unsafe {
        stream.addStreamOutput_type_sampleHandlerQueue_error(
            ProtocolObject::from_ref(&*output),
            SCStreamOutputType::Screen,
            Some(&queue),
        )
    }
    .map_err(|e| VzError::new(describe(&e)))?;
    // SAFETY: starting the stream built above; the block lives until it answers or times out.
    answered("start", |done| unsafe {
        stream.startCaptureWithCompletionHandler(Some(done))
    })?;
    let _ = ready.send(());
    // Waits for the stop; each time a beat passes first, a still screen's picture is repeated.
    let beat = Duration::from_millis(REPEAT_MS);
    while let Err(RecvTimeoutError::Timeout) = stop.recv_timeout(beat) {
        output.tick();
    }
    // SAFETY: stopping the stream started above.
    let stopped = answered("stop", |done| unsafe {
        stream.stopCaptureWithCompletionHandler(Some(done))
    });
    let finished = finish(&writer, &input, &output, width, height);
    drop(segments);
    stopped.and(finished)
}

/// The main display, handed over from the framework's callback.
struct Handed<T>(T);

// SAFETY: the display is moved once from the framework's callback to the one thread waiting for
// it and never shared; ScreenCaptureKit's content objects do not change after they are made.
unsafe impl<T> Send for Handed<T> {}

fn main_display() -> Result<Handed<Retained<SCDisplay>>, VzError> {
    let (tx, rx) = mpsc::channel::<Result<Handed<Retained<SCDisplay>>, String>>();
    let block = RcBlock::new(
        move |content: *mut SCShareableContent, error: *mut NSError| {
            // SAFETY: the framework passes each pointer valid or null for this call.
            let got = match (unsafe { Retained::retain(content) }, unsafe {
                error.as_ref()
            }) {
                (_, Some(e)) => Err(describe(e)),
                // SAFETY: reading the content's displays.
                (Some(c), None) => unsafe { c.displays() }
                    .firstObject()
                    .map(Handed)
                    .ok_or_else(|| "the guest has no display".to_owned()),
                (None, None) => Err("the screen's content could not be read".to_owned()),
            };
            let _ = tx.send(got);
        },
    );
    // SAFETY: asking for the shareable content; the block lives until it answers or times out.
    unsafe { SCShareableContent::getShareableContentWithCompletionHandler(&block) };
    match rx.recv_timeout(ANSWER) {
        Ok(got) => got.map_err(VzError::new),
        Err(_) => Err(not_answered("the screen's content")),
    }
}

fn not_answered(what: &str) -> VzError {
    VzError::new(format!(
        "ScreenCaptureKit gave no answer for {what} within {} s: is screen recording allowed for \
         the agent?",
        ANSWER.as_secs()
    ))
}

/// Waits for a completion handler that may carry an error.
fn answered(
    what: &str,
    call: impl FnOnce(&block2::DynBlock<dyn Fn(*mut NSError)>),
) -> Result<(), VzError> {
    let (tx, rx) = mpsc::channel::<Option<String>>();
    let block = RcBlock::new(move |error: *mut NSError| {
        // SAFETY: the framework passes the error valid or null for this call.
        let _ = tx.send(unsafe { error.as_ref() }.map(describe));
    });
    call(&block);
    match rx.recv_timeout(ANSWER) {
        Ok(None) => Ok(()),
        Ok(Some(e)) => Err(VzError::new(format!("the capture's {what} failed: {e}"))),
        Err(_) => Err(not_answered(&format!("the capture's {what}"))),
    }
}

/// The display's size in pixels, even, as the encoder needs.
fn pixels(display: &SCDisplay, filter: &SCContentFilter) -> Result<(u32, u32), VzError> {
    // SAFETY: reading the filter's scale and the display's size in points.
    let (scale, w, h) = unsafe { (filter.pointPixelScale(), display.width(), display.height()) };
    let scale = if scale > 0.0 { f64::from(scale) } else { 1.0 };
    let side = |points: isize| {
        let px = (f64::from(i32::try_from(points).unwrap_or(0)) * scale).round();
        let px = if px.is_finite() && px > 0.0 { px } else { 0.0 };
        // Rounded and clamped above, so the conversion keeps the value.
        let px = format!("{px:.0}").parse::<u32>().unwrap_or(0);
        px & !1
    };
    match (side(w), side(h)) {
        (0, _) | (_, 0) => Err(VzError::new("the display reports no size")),
        size => Ok(size),
    }
}

fn configure(spec: RecordSpec, w: u32, h: u32) -> Result<Retained<SCStreamConfiguration>, VzError> {
    let size = |v: u32| usize::try_from(v).map_err(|e| VzError::new(e.to_string()));
    let fps = i32::try_from(spec.fps).map_err(|e| VzError::new(e.to_string()))?;
    let (w, h) = (size(w)?, size(h)?);
    // SAFETY: a fresh configuration, set before any stream uses it.
    unsafe {
        let c = SCStreamConfiguration::new();
        c.setWidth(w);
        c.setHeight(h);
        c.setMinimumFrameInterval(CMTime::new(1, fps));
        c.setShowsCursor(spec.cursor);
        c.setShowMouseClicks(spec.clicks);
        c.setPixelFormat(BGRA);
        c.setQueueDepth(6);
        Ok(c)
    }
}

fn key(k: Option<&'static NSString>, what: &str) -> Result<&'static NSString, VzError> {
    k.ok_or_else(|| VzError::new(format!("AVFoundation has no {what}")))
}

fn number(v: u64) -> Retained<NSNumber> {
    NSNumber::numberWithUnsignedLongLong(v)
}

fn any(o: &NSObject) -> &AnyObject {
    o
}

/// The writer and its one video input, its segments going to `segments`.
pub(crate) fn writer(
    spec: RecordSpec,
    w: u32,
    h: u32,
    segments: &Segments,
) -> Result<(Retained<AVAssetWriter>, Retained<AVAssetWriterInput>), VzError> {
    // SAFETY: the framework's constant strings, read once.
    let (codec, compression_key, rate_key, fps_key, keyframe_key, codec_key, w_key, h_key, media) = unsafe {
        let codec = match spec.codec {
            Codec::H264 => AVVideoCodecTypeH264,
            Codec::Hevc => AVVideoCodecTypeHEVC,
        };
        (
            key(codec, "codec")?,
            key(AVVideoCompressionPropertiesKey, "compression key")?,
            key(AVVideoAverageBitRateKey, "bit rate key")?,
            key(AVVideoExpectedSourceFrameRateKey, "frame rate key")?,
            key(AVVideoMaxKeyFrameIntervalKey, "key frame key")?,
            key(AVVideoCodecKey, "codec key")?,
            key(AVVideoWidthKey, "width key")?,
            key(AVVideoHeightKey, "height key")?,
            AVMediaTypeVideo.ok_or_else(|| VzError::new("AVFoundation has no video type"))?,
        )
    };
    // About a twelfth of a bit a pixel a frame: a sharp screen, small while it is still.
    let bits = u64::from(w) * u64::from(h) * u64::from(spec.fps) / 12;
    let fps = number(u64::from(spec.fps));
    let (rate, wide, high) = (number(bits), number(u64::from(w)), number(u64::from(h)));
    let compression = NSDictionary::<NSString, AnyObject>::from_slices(
        &[rate_key, fps_key, keyframe_key],
        &[any(&rate), any(&fps), any(&fps)],
    );
    let settings = NSDictionary::<NSString, AnyObject>::from_slices(
        &[codec_key, w_key, h_key, compression_key],
        &[any(codec), any(&wide), any(&high), any(&compression)],
    );
    // SAFETY: a writer for fragmented MPEG-4 in segments, its delegate kept alive by the caller,
    // and one video input added before it starts.
    unsafe {
        let writer = AVAssetWriter::initWithContentType(AVAssetWriter::alloc(), UTTypeMPEG4Movie);
        writer.setOutputFileTypeProfile(AVFileTypeProfileMPEG4AppleHLS);
        writer.setPreferredOutputSegmentInterval(CMTime::new(SEGMENT_SECONDS, 1));
        writer.setDelegate(Some(ProtocolObject::from_ref(segments)));
        let input = AVAssetWriterInput::assetWriterInputWithMediaType_outputSettings(
            media,
            Some(&settings),
        );
        input.setExpectsMediaDataInRealTime(true);
        if !writer.canAddInput(&input) {
            return Err(VzError::new("the encoder refused the video settings"));
        }
        writer.addInput(&input);
        Ok((writer, input))
    }
}

/// Closes the file: the last frames encoded, the last segment out.
fn finish(
    writer: &AVAssetWriter,
    input: &AVAssetWriterInput,
    output: &Output,
    width: u32,
    height: u32,
) -> Result<RecordStats, VzError> {
    let (progress, failed) = output.outcome();
    if let Some(f) = failed {
        return Err(VzError::new(format!("the encoder failed: {f}")));
    }
    let Some(first) = progress.first else {
        return Err(VzError::new("no frame came from the screen"));
    };
    let (tx, rx) = mpsc::channel::<()>();
    let block = RcBlock::new(move || {
        let _ = tx.send(());
    });
    // SAFETY: finishing a writer that is writing; its input is marked finished first.
    unsafe {
        input.markAsFinished();
        writer.finishWritingWithCompletionHandler(&block);
    }
    if rx.recv_timeout(ANSWER).is_err() {
        return Err(VzError::new("the encoder did not finish the file in time"));
    }
    // SAFETY: reading the writer's status after it finished.
    if unsafe { writer.status() } == AVAssetWriterStatus::Failed {
        return Err(VzError::new(format!(
            "the encoder failed: {}",
            writer_error(writer)
        )));
    }
    Ok(RecordStats {
        frames: progress.frames,
        ms: span_ms(first, progress),
        width,
        height,
    })
}

/// Milliseconds from the first frame to the last, by their own times.
fn span_ms(first: CMTime, p: Progress) -> u64 {
    let ms = |t: CMTime| {
        let scale = i128::from(t.timescale.max(1));
        i128::from(t.value) * 1000 / scale
    };
    let last = p.last.unwrap_or(first);
    u64::try_from(ms(last) - ms(first)).unwrap_or(0)
}
