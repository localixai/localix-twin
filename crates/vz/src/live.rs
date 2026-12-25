//! The live screen's encoder (docs/CONTRACT.md T68): each picture of a screen through the Mac's
//! hardware H.264 encoder by itself, the moment it is given, scaled to the viewer by the encoder's
//! own session and turned upright first where the device is turned. What comes out goes to the
//! sink on the framework's queue, in order, its bytes still the framework's.

use crate::VzError;
use crate::picture::{Colours, Picture, Pool, Turn};
use block2::RcBlock;
use objc2_core_foundation::{
    CFBoolean, CFData, CFDictionary, CFNumber, CFRetained, CFString, CFType,
};
use objc2_core_media::{
    CMSampleBuffer, CMTime, kCMFormatDescriptionExtension_SampleDescriptionExtensionAtoms,
    kCMSampleAttachmentKey_NotSync, kCMTimeInvalid, kCMVideoCodecType_H264,
};
use objc2_core_video::{
    CVPixelBuffer, kCVImageBufferColorPrimaries_ITU_R_709_2, kCVImageBufferColorPrimaries_P3_D65,
    kCVImageBufferTransferFunction_sRGB, kCVImageBufferYCbCrMatrix_ITU_R_709_2,
};
use objc2_video_toolbox::{
    VTCompressionSession, VTEncodeInfoFlags, VTPixelRotationSession, VTSessionSetProperty,
    kVTCompressionPropertyKey_AllowFrameReordering, kVTCompressionPropertyKey_AverageBitRate,
    kVTCompressionPropertyKey_ColorPrimaries, kVTCompressionPropertyKey_ExpectedFrameRate,
    kVTCompressionPropertyKey_MaxKeyFrameInterval, kVTCompressionPropertyKey_ProfileLevel,
    kVTCompressionPropertyKey_RealTime, kVTCompressionPropertyKey_TransferFunction,
    kVTCompressionPropertyKey_YCbCrMatrix, kVTEncodeFrameOptionKey_ForceKeyFrame,
    kVTPixelRotationPropertyKey_Rotation, kVTProfileLevel_H264_High_AutoLevel, kVTRotation_180,
    kVTRotation_CCW90, kVTRotation_CW90, kVTVideoEncoderSpecification_EnableLowLatencyRateControl,
    kVTVideoEncoderSpecification_RequireHardwareAcceleratedVideoEncoder,
};
use std::ffi::c_char;
use std::ptr::NonNull;
use std::sync::Arc;

/// The pictures a second a screen makes at most.
const RATE: i64 = 60;
/// Thousandths of a bit a pixel at that rate: text that scrolls stays sharp.
const DENSITY: i64 = 120;
/// The least the encoder is given: a small picture of text.
const LEAST: i64 = 2_000_000;

/// The parts of a second its times are told in.
const SCALE: i32 = 10_000;

/// What the encoder made of one picture.
pub enum Encoded<'a> {
    /// Its H.264, each unit behind its length (AVCC).
    Picture {
        /// The number it was given with.
        number: u32,
        /// When it was made, as it was given.
        made: f64,
        /// The stream's `avcC` record, on a picture that decodes by itself.
        description: Option<Vec<u8>>,
        /// Its bytes.
        bytes: &'a [u8],
    },
    /// It was let go: the encoder had no room, or failed.
    Dropped {
        /// The number it was given with.
        number: u32,
    },
}

/// Where what is encoded goes; called on the framework's queue, one at a time.
pub type OnEncoded = Arc<dyn Fn(Encoded<'_>) + Send + Sync>;

/// An encoder of one viewer's pictures, all of one size.
pub struct LiveEncoder {
    session: CFRetained<VTCompressionSession>,
    turner: Option<Turner>,
    sink: OnEncoded,
    size: (u32, u32),
    colours: Colours,
    last: i64,
}

// SAFETY: a compression session may be used from any thread, and is from one at a time: every
// call needs `&mut self`.
unsafe impl Send for LiveEncoder {}

fn check(what: &str, status: i32) -> Result<(), VzError> {
    if status == 0 {
        Ok(())
    } else {
        Err(VzError::new(format!("{what} ({status})")))
    }
}

impl LiveEncoder {
    /// An encoder of `width` by `height` pictures (both even) in `colours`; whatever it is given is scaled to
    /// that.
    ///
    /// # Errors
    /// When this Mac's encoder does not take the size or the settings.
    pub fn new(
        (width, height): (u32, u32),
        colours: Colours,
        sink: OnEncoded,
    ) -> Result<Self, VzError> {
        let side = |v: u32| i32::try_from(v).unwrap_or(i32::MAX);
        let yes = CFBoolean::new(true);
        // SAFETY: the framework's constant keys.
        let keys = unsafe {
            [
                kVTVideoEncoderSpecification_EnableLowLatencyRateControl,
                kVTVideoEncoderSpecification_RequireHardwareAcceleratedVideoEncoder,
            ]
        };
        let spec = CFDictionary::from_slices(&keys, &[yes, yes]);
        let mut out: *mut VTCompressionSession = std::ptr::null_mut();
        // SAFETY: a dictionary of the documented keys, no callback (each picture brings its own
        // handler) and an out pointer.
        let status = unsafe {
            VTCompressionSession::create(
                None,
                side(width),
                side(height),
                kCMVideoCodecType_H264,
                Some(spec.as_opaque()),
                None,
                None,
                None,
                std::ptr::null_mut(),
                NonNull::from(&mut out),
            )
        };
        check("this Mac's video encoder did not start", status)?;
        let out = NonNull::new(out).ok_or_else(|| VzError::new("no video encoder"))?;
        // SAFETY: the session made for us (a +1 reference).
        let session = unsafe { CFRetained::from_raw(out) };
        let me = Self {
            session,
            turner: None,
            sink,
            size: (width, height),
            colours,
            last: 0,
        };
        me.settle()?;
        Ok(me)
    }

    fn settle(&self) -> Result<(), VzError> {
        let (w, h) = (i64::from(self.size.0), i64::from(self.size.1));
        let bits = (w * h * RATE * DENSITY / 1000).max(LEAST);
        let n = CFNumber::new_i64;
        let (rate, bits, never) = (n(RATE), n(bits), n(i64::from(i32::MAX)));
        // SAFETY: the framework's constant keys and values, each value of its key's type.
        let all: [(&CFString, &CFType); 9] = unsafe {
            [
                (kVTCompressionPropertyKey_RealTime, CFBoolean::new(true)),
                (
                    kVTCompressionPropertyKey_AllowFrameReordering,
                    CFBoolean::new(false),
                ),
                (kVTCompressionPropertyKey_ExpectedFrameRate, &*rate),
                (kVTCompressionPropertyKey_AverageBitRate, &*bits),
                (kVTCompressionPropertyKey_MaxKeyFrameInterval, &*never),
                (
                    kVTCompressionPropertyKey_ProfileLevel,
                    kVTProfileLevel_H264_High_AutoLevel,
                ),
                (
                    kVTCompressionPropertyKey_ColorPrimaries,
                    match self.colours {
                        Colours::Standard => kCVImageBufferColorPrimaries_ITU_R_709_2,
                        Colours::Wide => kCVImageBufferColorPrimaries_P3_D65,
                    },
                ),
                (
                    kVTCompressionPropertyKey_TransferFunction,
                    kCVImageBufferTransferFunction_sRGB,
                ),
                (
                    kVTCompressionPropertyKey_YCbCrMatrix,
                    kCVImageBufferYCbCrMatrix_ITU_R_709_2,
                ),
            ]
        };
        for (key, value) in all {
            // SAFETY: a live session, a key of its own and a value of that key's type.
            let status = unsafe { VTSessionSetProperty(&self.session, key, Some(value)) };
            check(&format!("the video encoder refused {key}"), status)?;
        }
        Ok(())
    }

    /// Whether it makes `size` pictures in `colours`.
    #[must_use]
    pub fn makes(&self, size: (u32, u32), colours: Colours) -> bool {
        (self.size, self.colours) == (size, colours)
    }

    /// Encodes `picture` as number `number`, made at `made` in ms; `key`: to decode by itself. The sink hears of it soon, or before this returns.
    ///
    /// # Errors
    /// When the encoder or the turn fails; the sink then hears nothing.
    pub fn encode(
        &mut self,
        picture: &Picture,
        number: u32,
        made: f64,
        key: bool,
    ) -> Result<(), VzError> {
        let turned;
        let buffer = if picture.turn == Turn::None {
            self.turner = None;
            &picture.buffer
        } else {
            turned = self.turned(picture)?;
            &turned
        };
        // The rate is kept by these times: a still screen earns its next picture more bits.
        // SAFETY: a time of plain numbers.
        let given = unsafe { CMTime::with_seconds(made / 1000.0, SCALE) }.value;
        // Pictures come in order even where the clock was set back.
        self.last = given.max(self.last + 1);
        // SAFETY: as above.
        let at = unsafe { CMTime::new(self.last, SCALE) };
        // SAFETY: the framework's constant key and an immutable constant time.
        let (force, never) = unsafe { (kVTEncodeFrameOptionKey_ForceKeyFrame, kCMTimeInvalid) };
        let options =
            CFDictionary::<CFString, CFBoolean>::from_slices(&[force], &[CFBoolean::new(true)]);
        let (sink, held) = (Arc::clone(&self.sink), picture.clone());
        let done = RcBlock::new(
            move |status: i32, flags: VTEncodeInfoFlags, sample: *mut CMSampleBuffer| {
                // The picture's memory is the encoder's until now.
                let _ = &held;
                // SAFETY: the sample the framework hands its handler, or null.
                let sample = unsafe { sample.as_ref() }
                    .filter(|_| status == 0 && !flags.contains(VTEncodeInfoFlags::FrameDropped));
                if !sample.is_some_and(|s| tell(s, number, made, &sink)) {
                    sink(Encoded::Dropped { number });
                }
            },
        );
        // SAFETY: a live session and buffer, and a handler the framework copies and calls once.
        let status = unsafe {
            self.session.encode_frame_with_output_handler(
                buffer,
                at,
                never,
                key.then(|| options.as_opaque()),
                std::ptr::null_mut(),
                RcBlock::as_ptr(&done),
            )
        };
        check("the video encoder failed", status)
    }

    fn turned(&mut self, picture: &Picture) -> Result<CFRetained<CVPixelBuffer>, VzError> {
        let (turn, stored) = (picture.turn, picture.stored());
        let turner = match self.turner.take() {
            Some(t) if t.turn == turn && t.stored == stored => t,
            _ => Turner::new(turn, stored)?,
        };
        let out = turner.pool.buffer()?;
        // SAFETY: a live session, a source of the size it was made for and a buffer of the turned
        // size.
        let status = unsafe { turner.session.rotate_image(&picture.buffer, &out) };
        self.turner = Some(turner);
        check("the picture could not be turned", status)?;
        Ok(out)
    }
}

impl Drop for LiveEncoder {
    /// Ends the session: no picture reaches the sink after this.
    fn drop(&mut self) {
        // SAFETY: a live session, used by nobody else.
        unsafe { self.session.invalidate() };
    }
}

/// Turns pictures of one size one way.
struct Turner {
    session: CFRetained<VTPixelRotationSession>,
    pool: Pool,
    turn: Turn,
    stored: (u32, u32),
}

impl Turner {
    fn new(turn: Turn, stored: (u32, u32)) -> Result<Self, VzError> {
        let mut out: *mut VTPixelRotationSession = std::ptr::null_mut();
        // SAFETY: an out pointer.
        let status = unsafe { VTPixelRotationSession::create(None, NonNull::from(&mut out)) };
        check("the picture's turning did not start", status)?;
        let out = NonNull::new(out).ok_or_else(|| VzError::new("nothing turns the picture"))?;
        // SAFETY: the session made for us (a +1 reference).
        let session = unsafe { CFRetained::from_raw(out) };
        // SAFETY: the framework's constant values.
        let way = unsafe {
            match turn {
                Turn::None => None,
                Turn::Right => Some(kVTRotation_CW90),
                Turn::Half => Some(kVTRotation_180),
                Turn::Left => Some(kVTRotation_CCW90),
            }
        };
        if let Some(way) = way {
            // SAFETY: a live session, its own key and a value of that key's type.
            let status = unsafe {
                VTSessionSetProperty(&session, kVTPixelRotationPropertyKey_Rotation, Some(way))
            };
            check("the picture cannot be turned", status)?;
        }
        Ok(Self {
            session,
            pool: Pool::new(turn.size(stored))?,
            turn,
            stored,
        })
    }
}

/// Hands picture `number` in `sample` to `sink`; false when there is none in it.
fn tell(sample: &CMSampleBuffer, number: u32, made: f64, sink: &OnEncoded) -> bool {
    // SAFETY: reading a live sample's data.
    let Some(data) = (unsafe { sample.data_buffer() }) else {
        return false;
    };
    let (mut here, mut total) = (0usize, 0usize);
    let mut at: *mut c_char = std::ptr::null_mut();
    // SAFETY: a live block buffer and three out pointers.
    let status = unsafe { data.data_pointer(0, &raw mut here, &raw mut total, &raw mut at) };
    if status != 0 || at.is_null() || here < total || total == 0 {
        return false;
    }
    // SAFETY: `total` bytes in one piece, as the framework just said, alive while `data` is.
    let bytes = unsafe { std::slice::from_raw_parts(at.cast::<u8>(), total) };
    let description = if decodes_alone(sample) {
        avcc(sample)
    } else {
        None
    };
    sink(Encoded::Picture {
        number,
        made,
        description,
        bytes,
    });
    true
}

/// Whether the sample is a key picture: one with no mark that it needs others.
fn decodes_alone(sample: &CMSampleBuffer) -> bool {
    // SAFETY: a live sample; its attachments are an array of dictionaries keyed by strings.
    let first = unsafe { sample.sample_attachments_array(false) }.and_then(|all| {
        // SAFETY: as above, each dictionary's values Core Foundation objects.
        let all = unsafe { all.cast_unchecked::<CFDictionary<CFString, CFType>>() };
        all.get(0)
    });
    first
        // SAFETY: the framework's constant key.
        .and_then(|a| a.get(unsafe { kCMSampleAttachmentKey_NotSync }))
        .and_then(|v| v.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool))
        != Some(true)
}

/// The sample's `avcC` record: how its stream is decoded.
fn avcc(sample: &CMSampleBuffer) -> Option<Vec<u8>> {
    // SAFETY: a live sample's description, and the framework's constant key into it.
    let atoms = unsafe {
        sample
            .format_description()?
            .extension(kCMFormatDescriptionExtension_SampleDescriptionExtensionAtoms)?
    };
    let atoms = atoms.downcast_ref::<CFDictionary>()?;
    // SAFETY: the atoms are a dictionary of each atom's name to its bytes.
    let atoms = unsafe { atoms.cast_unchecked::<CFString, CFType>() };
    let record = atoms.get(&CFString::from_str("avcC"))?;
    record.downcast_ref::<CFData>().map(CFData::to_vec)
}

#[cfg(test)]
#[path = "live_tests.rs"]
mod tests;
