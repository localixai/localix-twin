//! Records a screen from its frames (T49): pictures the host already holds (a twin's VNC frame,
//! blue, green, red and padding per pixel) are copied into pixel buffers and encoded by the same
//! AVAssetWriter as a guest's recording, into fragmented MP4 handed to the sink segment by segment.
//! This is how a twin with no macOS agent inside records: Linux, Android, iPhone, any attached
//! screen. The frameworks answer on their own queues and are waited on with a deadline, never
//! polled (LS-EVT-1).

use crate::VzError;
use crate::record::{ANSWER, writer};
use crate::record_objc::{Segments, writer_error};
use crate::record_spec::{Codec, Piece, RecordSpec, RecordStats, Sink};
use block2::RcBlock;
use objc2::AllocAnyThread;
use objc2::rc::Retained;
use objc2_av_foundation::{
    AVAssetWriter, AVAssetWriterInput, AVAssetWriterInputPixelBufferAdaptor, AVAssetWriterStatus,
};
use objc2_core_foundation::CFRetained;
use objc2_core_media::{CMTime, kCMTimeZero};
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferCreate, CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow,
    CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress,
};
use std::ptr::NonNull;
use std::sync::mpsc;

/// `kCVPixelFormatType_32BGRA`: the frame's own layout, taken by the encoder as it is.
const BGRA: u32 = 0x4247_5241;
/// Bytes a pixel.
const BYTES: usize = 4;

/// An encoder fed one picture at a time; [`FrameEncoder::finish`] closes the file.
pub struct FrameEncoder {
    writer: Retained<AVAssetWriter>,
    input: Retained<AVAssetWriterInput>,
    adaptor: Retained<AVAssetWriterInputPixelBufferAdaptor>,
    segments: Retained<Segments>,
    width: u32,
    height: u32,
    frames: u64,
    first: Option<u64>,
    last: Option<u64>,
}

impl FrameEncoder {
    /// An encoder for pictures of `width`×`height` (made even, as the encoder needs), at most
    /// `fps` a second.
    ///
    /// # Errors
    /// When the size is empty or the encoder refuses the settings.
    pub fn new(
        codec: Codec,
        fps: u32,
        width: u32,
        height: u32,
        sink: Sink,
    ) -> Result<Self, VzError> {
        let (width, height) = (width & !1, height & !1);
        if width == 0 || height == 0 {
            return Err(VzError::new("the screen has no size"));
        }
        let spec = RecordSpec {
            fps: fps.clamp(1, 120),
            cursor: false,
            codec,
            clicks: false,
        };
        let segments = Segments::new(sink);
        let (writer, input) = writer(spec, width, height, &segments)?;
        // SAFETY: an adaptor over the writer's one input, made before the writer starts; with no
        // attributes it takes the buffers it is given as they are.
        let adaptor = unsafe {
            AVAssetWriterInputPixelBufferAdaptor::initWithAssetWriterInput_sourcePixelBufferAttributes(
                AVAssetWriterInputPixelBufferAdaptor::alloc(),
                &input,
                None,
            )
        };
        Ok(Self {
            writer,
            input,
            adaptor,
            segments,
            width,
            height,
            frames: 0,
            first: None,
            last: None,
        })
    }

    /// The video's size in pixels.
    #[must_use]
    pub const fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Encodes one picture, `stride` bytes a row, at `at_ms` on the caller's clock. A picture of
    /// another size than the video's, one stamped at or before the last, or one the encoder has
    /// no room for yet is dropped: `Ok(false)`, as a live screen's frames are, never waited for.
    ///
    /// # Errors
    /// When the encoder fails.
    pub fn push(
        &mut self,
        bgra: &[u8],
        width: u32,
        height: u32,
        stride: usize,
        at_ms: u64,
    ) -> Result<bool, VzError> {
        if (width & !1, height & !1) != (self.width, self.height)
            || self.last.is_some_and(|l| at_ms <= l)
        {
            return Ok(false);
        }
        if self.first.is_none() {
            // SAFETY: the writer has not started: its first segment's time is set, then it starts
            // once, the video's own time beginning at zero with this first picture.
            let started = unsafe {
                self.writer.setInitialSegmentStartTime(kCMTimeZero);
                let ok = self.writer.startWriting();
                if ok {
                    self.writer.startSessionAtSourceTime(kCMTimeZero);
                }
                ok
            };
            if !started {
                return Err(VzError::new(writer_error(&self.writer)));
            }
            self.first = Some(at_ms);
        }
        // SAFETY: the input belongs to a writer that is writing.
        if !unsafe { self.input.isReadyForMoreMediaData() } {
            return Ok(false);
        }
        let buffer = self.picture(bgra, stride)?;
        let since = at_ms.saturating_sub(self.first.unwrap_or(at_ms));
        // SAFETY: a time of milliseconds, made from plain numbers.
        let at = unsafe { CMTime::new(i64::try_from(since).unwrap_or(i64::MAX), 1000) };
        // SAFETY: a whole picture of the video's size, at a time later than the last one.
        if !unsafe {
            self.adaptor
                .appendPixelBuffer_withPresentationTime(&buffer, at)
        } {
            return Err(VzError::new(writer_error(&self.writer)));
        }
        self.frames += 1;
        self.last = Some(at_ms);
        if self.frames == 1 {
            self.segments.hear(Piece::First);
        }
        Ok(true)
    }

    /// A new pixel buffer holding the picture, row by row.
    fn picture(&self, bgra: &[u8], stride: usize) -> Result<CFRetained<CVPixelBuffer>, VzError> {
        let (w, h) = (to_usize(self.width), to_usize(self.height));
        let row = w * BYTES;
        if stride < row || bgra.len() < stride * (h - 1) + row {
            return Err(VzError::new("the picture is smaller than its size says"));
        }
        let mut out: *mut CVPixelBuffer = std::ptr::null_mut();
        // SAFETY: a buffer of the video's size in the frame's own layout, written to `out`, which
        // we own on success (a +1 reference).
        let status =
            unsafe { CVPixelBufferCreate(None, w, h, BGRA, None, NonNull::from(&mut out)) };
        let out = NonNull::new(out)
            .filter(|_| status == 0)
            .ok_or_else(|| VzError::new(format!("no pixel buffer for the frame ({status})")))?;
        // SAFETY: the buffer the framework made for us, released when the value drops.
        let buffer = unsafe { CFRetained::from_raw(out) };
        // SAFETY: the buffer is locked for writing while its rows are copied, then unlocked; each
        // row copied is within both the picture (checked above) and the buffer (its own stride
        // and height).
        unsafe {
            CVPixelBufferLockBaseAddress(&buffer, CVPixelBufferLockFlags(0));
            let base = CVPixelBufferGetBaseAddress(&buffer).cast::<u8>();
            let pitch = CVPixelBufferGetBytesPerRow(&buffer);
            if !base.is_null() && pitch >= row {
                for y in 0..h {
                    let from = bgra.as_ptr().add(y * stride);
                    std::ptr::copy_nonoverlapping(from, base.add(y * pitch), row);
                }
            }
            CVPixelBufferUnlockBaseAddress(&buffer, CVPixelBufferLockFlags(0));
        }
        Ok(buffer)
    }

    /// Closes the file once the last segment has gone to the sink.
    ///
    /// # Errors
    /// When no picture was ever pushed, or the encoder failed.
    pub fn finish(self) -> Result<RecordStats, VzError> {
        let (Some(first), Some(last)) = (self.first, self.last) else {
            return Err(VzError::new("no frame came from the screen"));
        };
        let (tx, rx) = mpsc::channel::<()>();
        let block = RcBlock::new(move || {
            let _ = tx.send(());
        });
        // SAFETY: finishing a writer that is writing; its input is marked finished first.
        unsafe {
            self.input.markAsFinished();
            self.writer.finishWritingWithCompletionHandler(&block);
        }
        if rx.recv_timeout(ANSWER).is_err() {
            return Err(VzError::new("the encoder did not finish the file in time"));
        }
        // SAFETY: reading the writer's status after it finished.
        if unsafe { self.writer.status() } == AVAssetWriterStatus::Failed {
            return Err(VzError::new(format!(
                "the encoder failed: {}",
                writer_error(&self.writer)
            )));
        }
        Ok(RecordStats {
            frames: self.frames,
            ms: last - first,
            width: self.width,
            height: self.height,
        })
    }
}

fn to_usize(n: u32) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}

#[cfg(test)]
#[path = "record_host_tests.rs"]
mod tests;
