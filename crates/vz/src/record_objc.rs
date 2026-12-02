//! The two objects the frameworks call during a recording: the stream's output, which hands each
//! complete frame of the display to the writer, and the writer's delegate, which hands each
//! finished segment of the fragmented MP4 to the sink.

use crate::objc::describe;
use crate::record_spec::{Piece, Sink};
use objc2::rc::Retained;
use objc2::runtime::NSObject;
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send};
use objc2_av_foundation::{
    AVAssetSegmentType, AVAssetWriter, AVAssetWriterDelegate, AVAssetWriterInput,
};
use objc2_core_foundation::{CFRetained, Type as _};
use objc2_core_media::{
    CMClock, CMSampleBuffer, CMSampleTimingInfo, CMTime, kCMTimeInvalid, kCMTimeZero,
};
use objc2_foundation::{NSData, NSObjectProtocol};
use objc2_screen_capture_kit::{SCStream, SCStreamOutput, SCStreamOutputType};
use std::ptr::NonNull;
use std::sync::{Mutex, PoisonError};

/// What the output has done so far.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Progress {
    /// Frames the writer took.
    pub(crate) frames: u64,
    /// The first frame's time; none before the first frame.
    pub(crate) first: Option<CMTime>,
    /// The last frame's time.
    pub(crate) last: Option<CMTime>,
}

/// A still screen's picture is written again this often, so segments keep closing and the file
/// keeps growing while nothing moves: the stream sends nothing at all then.
pub(crate) const REPEAT_MS: u64 = 500;

#[derive(Default)]
struct State {
    progress: Progress,
    failed: Option<String>,
    /// The last picture written, to repeat while the screen is still.
    held: Option<CFRetained<CMSampleBuffer>>,
}

pub(crate) struct OutputIvars {
    writer: Retained<AVAssetWriter>,
    input: Retained<AVAssetWriterInput>,
    /// Told when the first frame is written.
    segments: Retained<Segments>,
    state: Mutex<State>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and this class adds no Drop.
    #[unsafe(super(NSObject))]
    #[name = "LocalixTwinRecordOutput"]
    #[ivars = OutputIvars]
    pub(crate) struct Output;

    // SAFETY: NSObjectProtocol has no requirements.
    unsafe impl NSObjectProtocol for Output {}

    // SAFETY: the method below matches the protocol's signature.
    unsafe impl SCStreamOutput for Output {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        fn did_output(
            &self,
            _stream: &SCStream,
            sample: &CMSampleBuffer,
            kind: SCStreamOutputType,
        ) {
            if kind.0 == SCStreamOutputType::Screen.0 {
                self.frame(sample);
            }
        }
    }
);

fn ms(t: CMTime) -> i128 {
    i128::from(t.value) * 1000 / i128::from(t.timescale.max(1))
}

impl Output {
    pub(crate) fn new(
        writer: Retained<AVAssetWriter>,
        input: Retained<AVAssetWriterInput>,
        segments: Retained<Segments>,
    ) -> Retained<Self> {
        let this = Self::alloc().set_ivars(OutputIvars {
            writer,
            input,
            segments,
            state: Mutex::new(State::default()),
        });
        // SAFETY: NSObject's init on a freshly allocated object with its ivars set.
        unsafe { msg_send![super(this), init] }
    }

    /// What was written, and the first failure if the encoder gave up.
    pub(crate) fn outcome(&self) -> (Progress, Option<String>) {
        let s = self
            .ivars()
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        (s.progress, s.failed.clone())
    }

    fn frame(&self, sample: &CMSampleBuffer) {
        // SAFETY: the stream hands a buffer valid for the duration of this call; a frame of a
        // still screen carries no picture (no image buffer).
        let (valid, picture) = unsafe { (sample.is_valid(), sample.image_buffer().is_some()) };
        if !valid {
            return;
        }
        // SAFETY: the same valid buffer.
        let at = unsafe { sample.presentation_time_stamp() };
        let iv = self.ivars();
        let mut state = iv.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.failed.is_some() {
            return;
        }
        if picture {
            self.write(&mut state, sample, at);
            if state.failed.is_none() {
                state.held = Some(sample.retain());
            }
        }
    }

    /// Called every [`REPEAT_MS`] while recording: writes the last picture again, at the host
    /// clock's time (the stream's own clock), when the screen has been still that long.
    pub(crate) fn tick(&self) {
        // SAFETY: reading the host time clock, the clock the stream stamps its frames with.
        let now = unsafe { CMClock::host_time_clock().time() };
        let mut state = self
            .ivars()
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let still = state
            .progress
            .last
            .is_some_and(|last| ms(now) - ms(last) >= i128::from(REPEAT_MS));
        if state.failed.is_none()
            && still
            && let Some(again) = state.held.clone().and_then(|h| retimed(&h, now))
        {
            self.write(&mut state, &again, now);
        }
    }

    fn write(&self, state: &mut State, sample: &CMSampleBuffer, at: CMTime) {
        let iv = self.ivars();
        if state.progress.last.is_some_and(|last| ms(at) <= ms(last)) {
            return; // a frame stamped before one written (a repeat overtook it): times only rise
        }
        if state.progress.first.is_none() {
            // SAFETY: the writer has not started: its first segment's time may be set, then it
            // starts once. The video's own time starts at zero with this first frame.
            let started = unsafe {
                iv.writer.setInitialSegmentStartTime(kCMTimeZero);
                let ok = iv.writer.startWriting();
                if ok {
                    iv.writer.startSessionAtSourceTime(kCMTimeZero);
                }
                ok
            };
            if !started {
                state.failed = Some(writer_error(&iv.writer));
                return;
            }
            state.progress.first = Some(at);
        }
        // SAFETY: the input belongs to a writer that is writing; the buffer is valid here.
        if !unsafe { iv.input.isReadyForMoreMediaData() } {
            return; // the encoder is behind: a live capture drops the frame rather than wait
        }
        // Frames carry the host clock's time (how long the machine has run); the video counts from
        // its first frame instead.
        if state.progress.frames == 0 {
            state.progress.first = Some(at); // the video starts with the first frame written
        }
        let first = state.progress.first.unwrap_or(at);
        // SAFETY: two valid times of the same clock.
        let Some(copy) = retimed(sample, unsafe { at.subtract(first) }) else {
            return;
        };
        // SAFETY: as above.
        if unsafe { iv.input.appendSampleBuffer(&copy) } {
            state.progress.frames += 1;
            state.progress.last = Some(at);
            if state.progress.frames == 1 {
                iv.segments.hear(Piece::First);
            }
        } else {
            state.failed = Some(writer_error(&iv.writer));
        }
    }
}

/// The same picture at another time.
fn retimed(held: &CMSampleBuffer, at: CMTime) -> Option<CFRetained<CMSampleBuffer>> {
    // SAFETY: reading a framework constant.
    let invalid = unsafe { kCMTimeInvalid };
    let timing = CMSampleTimingInfo {
        duration: invalid,
        presentationTimeStamp: at,
        decodeTimeStamp: invalid,
    };
    let mut out: *mut CMSampleBuffer = std::ptr::null_mut();
    // SAFETY: one timing entry for a one-picture buffer; the copy is written to `out`, which we
    // own on success (a +1 reference).
    let status = unsafe {
        CMSampleBuffer::create_copy_with_new_timing(
            None,
            held,
            1,
            &raw const timing,
            NonNull::from(&mut out),
        )
    };
    let out = NonNull::new(out)?;
    // SAFETY: the copy the framework made for us, released when the value drops.
    let copy = unsafe { CFRetained::from_raw(out) };
    (status == 0).then_some(copy)
}

/// The writer's own words for why it failed.
pub(crate) fn writer_error(writer: &AVAssetWriter) -> String {
    // SAFETY: reading the writer's error property.
    unsafe { writer.error() }.map_or_else(|| "the encoder stopped".to_owned(), |e| describe(&e))
}

pub(crate) struct SegmentsIvars {
    sink: Mutex<Sink>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and this class adds no Drop.
    #[unsafe(super(NSObject))]
    #[name = "LocalixTwinRecordSegments"]
    #[ivars = SegmentsIvars]
    pub(crate) struct Segments;

    // SAFETY: NSObjectProtocol has no requirements.
    unsafe impl NSObjectProtocol for Segments {}

    // SAFETY: the method below matches the protocol's signature.
    unsafe impl AVAssetWriterDelegate for Segments {
        #[unsafe(method(assetWriter:didOutputSegmentData:segmentType:))]
        fn segment(&self, _writer: &AVAssetWriter, data: &NSData, _kind: AVAssetSegmentType) {
            let bytes = data.to_vec();
            self.hear(Piece::Bytes(&bytes));
        }
    }
);

impl Segments {
    pub(crate) fn new(sink: Sink) -> Retained<Self> {
        let this = Self::alloc().set_ivars(SegmentsIvars {
            sink: Mutex::new(sink),
        });
        // SAFETY: NSObject's init on a freshly allocated object with its ivars set.
        unsafe { msg_send![super(this), init] }
    }

    /// Passes a piece to the sink, one at a time.
    pub(crate) fn hear(&self, piece: Piece<'_>) {
        let mut sink = self
            .ivars()
            .sink
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        sink(piece);
    }
}
