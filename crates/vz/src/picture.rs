//! One picture of a screen on its way to the live encoder (docs/CONTRACT.md T68): a display's own
//! IOSurface, handed on as it is; a picture another process wrote into memory shared with it, copied
//! once, as the Mac's encoder does not take the order its colours come in; or a frame held in this
//! process's own memory, copied once too.

use crate::VzError;
use objc2_core_foundation::CFNumber;
use objc2_core_foundation::{CFDictionary, CFRetained, CFString, CFType};
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferCreateWithIOSurface, CVPixelBufferGetBaseAddress,
    CVPixelBufferGetBytesPerRow, CVPixelBufferGetHeight, CVPixelBufferGetWidth,
    CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferPool,
    CVPixelBufferUnlockBaseAddress, kCVPixelBufferHeightKey, kCVPixelBufferIOSurfacePropertiesKey,
    kCVPixelBufferPixelFormatTypeKey, kCVPixelBufferWidthKey,
};
use objc2_io_surface::IOSurfaceRef;
use std::ffi::c_void;
use std::fs::File;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::ptr::NonNull;

/// `kCVPixelFormatType_32BGRA`.
const BGRA: u32 = 0x4247_5241;
/// Bytes a pixel.
const BYTES: usize = 4;

/// How far a device is turned from the way its panel is built: what turns its picture upright.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Turn {
    /// Upright as it is.
    #[default]
    None,
    /// A quarter clockwise.
    Right,
    /// Half a turn.
    Half,
    /// A quarter counter-clockwise.
    Left,
}

impl Turn {
    /// The size of a `width` by `height` picture once turned.
    #[must_use]
    pub const fn size(self, (width, height): (u32, u32)) -> (u32, u32) {
        match self {
            Self::None | Self::Half => (width, height),
            Self::Right | Self::Left => (height, width),
        }
    }
}

/// The colours a picture's numbers stand for: every screen here counts brightness as sRGB does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Colours {
    /// sRGB's own.
    #[default]
    Standard,
    /// Display P3's, an iPhone's.
    Wide,
}

/// One picture.
#[derive(Clone)]
pub struct Picture {
    pub(crate) buffer: CFRetained<CVPixelBuffer>,
    /// What its numbers stand for.
    pub colours: Colours,
    /// What turns it upright.
    pub turn: Turn,
}

// SAFETY: a pixel buffer is a Core Foundation object, retained and released from any thread; its
// pixels are only read here, by the encoder.
unsafe impl Send for Picture {}

fn made(status: i32, out: *mut CVPixelBuffer) -> Result<CFRetained<CVPixelBuffer>, VzError> {
    let out = NonNull::new(out)
        .filter(|_| status == 0)
        .ok_or_else(|| VzError::new(format!("no pixel buffer for the picture ({status})")))?;
    // SAFETY: a buffer a `Create` function made for us (a +1 reference), released with the value.
    Ok(unsafe { CFRetained::from_raw(out) })
}

/// What `surface` says its colours are.
fn colours(surface: &IOSurfaceRef) -> Colours {
    let said = surface.value(&CFString::from_static_str("IOSurfaceColorPrimaries"));
    let wide = said.is_some_and(|v| {
        v.downcast_ref::<CFString>()
            .is_some_and(|s| s.to_string() == "P3_D65")
    });
    if wide {
        Colours::Wide
    } else {
        Colours::Standard
    }
}

impl Picture {
    /// The picture in `surface`, a display's own.
    ///
    /// # Errors
    /// When the framework makes no buffer over it.
    pub(crate) fn of_surface(surface: &IOSurfaceRef, turn: Turn) -> Result<Self, VzError> {
        let mut out: *mut CVPixelBuffer = std::ptr::null_mut();
        // SAFETY: a live surface, which the buffer retains, and an out pointer.
        let status = unsafe {
            CVPixelBufferCreateWithIOSurface(None, surface, None, NonNull::from(&mut out))
        };
        Ok(Self {
            buffer: made(status, out)?,
            colours: colours(surface),
            turn,
        })
    }

    /// Its size as it is stored, before any turn.
    #[must_use]
    pub fn stored(&self) -> (u32, u32) {
        let side = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        (
            side(CVPixelBufferGetWidth(&self.buffer)),
            side(CVPixelBufferGetHeight(&self.buffer)),
        )
    }

    /// Its size once upright.
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        self.turn.size(self.stored())
    }
}

/// A file mapped into memory.
struct Mapped {
    at: NonNull<c_void>,
    len: usize,
}

// SAFETY: plain memory shared with another process, read through a raw pointer by its one owner.
unsafe impl Send for Mapped {}

impl Drop for Mapped {
    fn drop(&mut self) {
        // SAFETY: the mapping made in `Shared::new`, of this length, which nothing else points
        // into.
        unsafe {
            libc::munmap(self.at.as_ptr(), self.len);
        }
    }
}

/// Memory shared with another process, which writes RGBA pictures into it.
pub struct Shared {
    map: Mapped,
    buffers: Buffers,
}

impl Shared {
    /// Makes the file at `path`, for this user alone, with room for `len` bytes, and maps it.
    ///
    /// # Errors
    /// When the file cannot be made or mapped.
    pub fn new(path: &Path, len: usize) -> Result<Self, VzError> {
        let fail =
            |e: std::io::Error| VzError::new(format!("no shared memory for the screen: {e}"));
        let _ = std::fs::remove_file(path);
        let file = File::options()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
            .map_err(fail)?;
        file.set_len(len as u64).map_err(fail)?;
        // SAFETY: a new shared mapping of a file just made with this length.
        let at = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                len,
                libc::PROT_READ,
                libc::MAP_SHARED,
                file.as_raw_fd(),
                0,
            )
        };
        if at == libc::MAP_FAILED {
            return Err(fail(std::io::Error::last_os_error()));
        }
        let at = NonNull::new(at).ok_or_else(|| VzError::new("the screen's memory is nowhere"))?;
        Ok(Self {
            map: Mapped { at, len },
            buffers: Buffers::default(),
        })
    }

    /// The `width` by `height` picture at its start, rows top down and next to each other.
    ///
    /// # Errors
    /// When it is larger than the memory, or there is no buffer for it.
    pub fn picture(&mut self, width: u32, height: u32) -> Result<Picture, VzError> {
        let side = |n: u32| usize::try_from(n).unwrap_or(usize::MAX);
        let (row, rows) = (side(width).saturating_mul(BYTES), side(height));
        if row == 0 || rows == 0 || row.saturating_mul(rows) > self.map.len {
            return Err(VzError::new(format!(
                "a {width}x{height} picture is not in the screen's memory"
            )));
        }
        let buffer = self.buffers.of((width, height))?;
        let from = self.map.at.as_ptr().cast::<u8>().cast_const();
        // SAFETY: each row read is within the mapping (checked above). The other process may write
        // meanwhile: the bytes are plain, and a picture torn that way is followed by the next.
        unsafe {
            write_rows(&buffer, (row, rows), |y, to| {
                swap_red_and_blue(from.add(y * row), to, side(width));
            });
        }
        Ok(plain(buffer))
    }
}

/// The picture in `buffer`, as it is.
const fn plain(buffer: CFRetained<CVPixelBuffer>) -> Picture {
    Picture {
        buffer,
        colours: Colours::Standard,
        turn: Turn::None,
    }
}

/// Writes `rows` rows of `row` bytes into `buffer`: `write` gets each one's number and where it goes.
///
/// # Safety
/// `write` writes at most `row` bytes where it is told to.
unsafe fn write_rows(
    buffer: &CVPixelBuffer,
    (row, rows): (usize, usize),
    write: impl Fn(usize, *mut u8),
) {
    // SAFETY: the buffer is locked while its rows are written, then unlocked; each row is within
    // it, by its own pitch and height.
    unsafe {
        CVPixelBufferLockBaseAddress(buffer, CVPixelBufferLockFlags(0));
        let to = CVPixelBufferGetBaseAddress(buffer).cast::<u8>();
        let pitch = CVPixelBufferGetBytesPerRow(buffer);
        if !to.is_null() && pitch >= row {
            for y in 0..rows.min(CVPixelBufferGetHeight(buffer)) {
                write(y, to.add(y * pitch));
            }
        }
        CVPixelBufferUnlockBaseAddress(buffer, CVPixelBufferLockFlags(0));
    }
}

/// Makes pictures of a frame held in memory, blue first, as a screen session holds one.
#[derive(Default)]
pub struct Painter {
    buffers: Buffers,
}

impl Painter {
    /// The picture of `pixels`, rows top down and next to each other, four bytes a pixel: blue,
    /// green, red and one that says nothing.
    ///
    /// # Errors
    /// When there are fewer than the size has, or there is no buffer for them.
    pub fn picture(
        &mut self,
        (width, height): (u32, u32),
        pixels: &[u8],
    ) -> Result<Picture, VzError> {
        let side = |n: u32| usize::try_from(n).unwrap_or(usize::MAX);
        let (row, rows) = (side(width).saturating_mul(BYTES), side(height));
        if row == 0 || rows == 0 || pixels.len() < row.saturating_mul(rows) {
            return Err(VzError::new(format!(
                "a frame of {} bytes is no {width}x{height} picture",
                pixels.len()
            )));
        }
        let buffer = self.buffers.of((width, height))?;
        // SAFETY: each row copied is within `pixels` (checked above) and is `row` bytes long.
        unsafe {
            write_rows(&buffer, (row, rows), |y, to| {
                std::ptr::copy_nonoverlapping(pixels.as_ptr().add(y * row), to, row);
            });
        }
        Ok(plain(buffer))
    }
}

/// Copies `n` pixels, their first and third bytes changing places.
///
/// # Safety
/// `from` and `to` have `n` pixels to read and to write, which do not overlap.
unsafe fn swap_red_and_blue(from: *const u8, to: *mut u8, n: usize) {
    let (from, to) = (from.cast::<[u8; BYTES]>(), to.cast::<[u8; BYTES]>());
    for i in 0..n {
        // SAFETY: the caller's promise; an array of bytes has no alignment to keep.
        unsafe {
            let [r, g, b, a] = from.add(i).read();
            to.add(i).write([b, g, r, a]);
        }
    }
}

/// Buffers of the size of the last picture.
#[derive(Default)]
struct Buffers(Option<((u32, u32), Pool)>);

impl Buffers {
    /// A free one of `size`.
    fn of(&mut self, size: (u32, u32)) -> Result<CFRetained<CVPixelBuffer>, VzError> {
        let pool = match self.0.take() {
            Some((of, pool)) if of == size => pool,
            _ => Pool::new(size)?,
        };
        let buffer = pool.buffer()?;
        self.0 = Some((size, pool));
        Ok(buffer)
    }
}

/// Buffers of one size, used again and again.
pub(crate) struct Pool(CFRetained<CVPixelBufferPool>);

// SAFETY: a buffer pool is a Core Foundation object that hands its buffers out from any thread.
unsafe impl Send for Pool {}

impl Pool {
    /// Of `width` by `height` BGRA buffers over IOSurfaces.
    pub(crate) fn new((width, height): (u32, u32)) -> Result<Self, VzError> {
        let nothing = CFDictionary::<CFString, CFType>::empty();
        let n = |v: u32| CFNumber::new_i64(i64::from(v));
        let (format, w, h) = (n(BGRA), n(width), n(height));
        // SAFETY: the framework's constant keys.
        let keys = unsafe {
            [
                kCVPixelBufferPixelFormatTypeKey,
                kCVPixelBufferWidthKey,
                kCVPixelBufferHeightKey,
                kCVPixelBufferIOSurfacePropertiesKey,
            ]
        };
        let values: [&CFType; 4] = [&format, &w, &h, nothing.as_ref()];
        let attributes = CFDictionary::from_slices(&keys, &values);
        let mut out: *mut CVPixelBufferPool = std::ptr::null_mut();
        // SAFETY: a dictionary of the documented keys and types, and an out pointer.
        let status = unsafe {
            CVPixelBufferPool::create(
                None,
                None,
                Some(attributes.as_opaque()),
                NonNull::from(&mut out),
            )
        };
        let out = NonNull::new(out)
            .filter(|_| status == 0)
            .ok_or_else(|| VzError::new(format!("no buffers for the picture ({status})")))?;
        // SAFETY: the pool made for us (a +1 reference).
        Ok(Self(unsafe { CFRetained::from_raw(out) }))
    }

    /// A free buffer.
    pub(crate) fn buffer(&self) -> Result<CFRetained<CVPixelBuffer>, VzError> {
        let mut out: *mut CVPixelBuffer = std::ptr::null_mut();
        // SAFETY: a live pool and an out pointer.
        let status = unsafe {
            CVPixelBufferPool::create_pixel_buffer(None, &self.0, NonNull::from(&mut out))
        };
        made(status, out)
    }
}
