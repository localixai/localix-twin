//! The main display's modes, read and set through CoreGraphics (docs/CONTRACT.md T44), for the
//! agent inside a macOS guest. A mode is `[width, height, pixel width, pixel height]`, points
//! first. The low-resolution twins of HiDPI modes are listed too, so a caller can tell them apart.

use crate::VzError;

/// A mode: width and height in points, then in pixels.
pub type RawMode = [usize; 4];

/// Every mode the main display offers.
///
/// # Errors
/// When there is no display to ask, or not on macOS.
pub fn modes() -> Result<Vec<RawMode>, VzError> {
    os::modes()
}

/// The main display's mode now.
///
/// # Errors
/// As `modes`.
pub fn current() -> Result<RawMode, VzError> {
    os::current()
}

/// Makes `want`, one of `modes()`, the main display's mode, for good.
///
/// # Errors
/// When the display has no such mode or refuses it.
pub fn set(want: RawMode) -> Result<(), VzError> {
    os::set(want)
}

#[cfg(target_os = "macos")]
mod os {
    use super::RawMode;
    use crate::VzError;
    use objc2_core_foundation::{CFBoolean, CFDictionary, CFRetained, CFString, Type as _};
    use objc2_core_graphics::{
        CGBeginDisplayConfiguration, CGCompleteDisplayConfiguration,
        CGConfigureDisplayWithDisplayMode, CGConfigureOption, CGDisplayConfigRef,
        CGDisplayCopyAllDisplayModes, CGDisplayCopyDisplayMode, CGDisplayMode, CGError,
        CGMainDisplayID, kCGDisplayShowDuplicateLowResolutionModes,
    };

    fn raw(m: &CGDisplayMode) -> RawMode {
        let m = Some(m);
        [
            CGDisplayMode::width(m),
            CGDisplayMode::height(m),
            CGDisplayMode::pixel_width(m),
            CGDisplayMode::pixel_height(m),
        ]
    }

    /// The modes as CoreGraphics' objects, the low-resolution twins included.
    fn all() -> Result<Vec<CFRetained<CGDisplayMode>>, VzError> {
        // SAFETY: a framework constant, read once.
        let key: &CFString = unsafe { kCGDisplayShowDuplicateLowResolutionModes };
        let options =
            CFDictionary::<CFString, CFBoolean>::from_slices(&[key], &[CFBoolean::new(true)]);
        // SAFETY: the options dictionary maps a CFString to a CFBoolean, as the call expects.
        let list =
            unsafe { CGDisplayCopyAllDisplayModes(CGMainDisplayID(), Some(options.as_opaque())) }
                .ok_or_else(|| VzError::new("this machine has no display to ask"))?;
        let mut out = Vec::new();
        for i in 0..list.count() {
            // SAFETY: `i` is below the count, and the array holds CGDisplayMode values; the
            // reference is retained before the array goes.
            let item = unsafe { list.value_at_index(i) };
            // SAFETY: as above, a non-null CGDisplayMode the array owns.
            if let Some(m) = unsafe { item.cast::<CGDisplayMode>().as_ref() } {
                out.push(m.retain());
            }
        }
        Ok(out)
    }

    pub(super) fn modes() -> Result<Vec<RawMode>, VzError> {
        Ok(all()?.iter().map(|m| raw(m)).collect())
    }

    pub(super) fn current() -> Result<RawMode, VzError> {
        CGDisplayCopyDisplayMode(CGMainDisplayID())
            .map(|m| raw(&m))
            .ok_or_else(|| VzError::new("this machine has no display to ask"))
    }

    fn check(what: &str, e: CGError) -> Result<(), VzError> {
        if e == CGError::Success {
            Ok(())
        } else {
            Err(VzError::new(format!(
                "the display refused {what}: error {}",
                e.0
            )))
        }
    }

    pub(super) fn set(want: RawMode) -> Result<(), VzError> {
        let mode = all()?
            .into_iter()
            .find(|m| raw(m) == want)
            .ok_or_else(|| VzError::new("the display has no such mode"))?;
        let mut config: CGDisplayConfigRef = std::ptr::null_mut();
        // SAFETY: `config` is a valid place for the configuration the call makes.
        check("a configuration", unsafe {
            CGBeginDisplayConfiguration(&raw mut config)
        })?;
        // SAFETY: `config` was just made; the mode is one of this display's, alive here.
        let set = unsafe {
            CGConfigureDisplayWithDisplayMode(config, CGMainDisplayID(), Some(&mode), None)
        };
        check("the mode", set)?;
        // SAFETY: `config` was made above and is completed once, which releases it.
        let done =
            unsafe { CGCompleteDisplayConfiguration(config, CGConfigureOption::Permanently) };
        check("the mode", done)
    }
}

#[cfg(not(target_os = "macos"))]
mod os {
    use super::RawMode;
    use crate::VzError;

    fn none() -> VzError {
        VzError::new("display modes are macOS's")
    }

    pub(super) fn modes() -> Result<Vec<RawMode>, VzError> {
        Err(none())
    }

    pub(super) fn current() -> Result<RawMode, VzError> {
        Err(none())
    }

    pub(super) fn set(_want: RawMode) -> Result<(), VzError> {
        Err(none())
    }
}
