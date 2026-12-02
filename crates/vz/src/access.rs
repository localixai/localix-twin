//! What this process may do on its own screen, asked of macOS without a prompt
//! (docs/CONTRACT.md T41): Accessibility, Screen Recording, and Automation of an app by its
//! bundle identifier. Each answer is the responsible process's, which for the guest's agent is
//! the agent itself, so the programs it starts act with the same. Elsewhere than macOS there is
//! nothing to ask: every answer is `None`.

/// Whether this process is trusted for Accessibility.
#[must_use]
pub fn accessibility() -> Option<bool> {
    on_macos(mac::accessibility)
}

/// Whether this process may capture the screen.
#[must_use]
pub fn screen_capture() -> Option<bool> {
    on_macos(mac::screen_capture)
}

/// The status of sending Apple events to the app `bundle_id`, never asking: 0 allowed, -1743
/// denied, -1744 not yet asked, -600 the app does not run.
#[must_use]
pub fn automation(bundle_id: &str) -> Option<i32> {
    on_macos(|| mac::automation(bundle_id))
}

/// `ask`'s answer on macOS; nothing elsewhere.
fn on_macos<T>(ask: impl FnOnce() -> T) -> Option<T> {
    cfg!(target_os = "macos").then(ask)
}

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::c_void;

    /// `AEDesc`: a descriptor type and an opaque handle.
    #[repr(C)]
    struct AeDesc {
        descriptor_type: u32,
        data_handle: *mut c_void,
    }

    /// `typeApplicationBundleID`, 'bund'.
    const TYPE_BUNDLE_ID: u32 = u32::from_be_bytes(*b"bund");
    /// `typeWildCard`, '****': any event class and id.
    const WILDCARD: u32 = u32::from_be_bytes(*b"****");

    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXIsProcessTrusted() -> u8;
        fn AECreateDesc(kind: u32, data: *const c_void, size: isize, out: *mut AeDesc) -> i16;
        fn AEDisposeDesc(desc: *mut AeDesc) -> i16;
        fn AEDeterminePermissionToAutomateTarget(
            target: *const AeDesc,
            class: u32,
            id: u32,
            ask: u8,
        ) -> i32;
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGPreflightScreenCaptureAccess() -> u8;
    }

    pub(super) fn accessibility() -> bool {
        // SAFETY: takes nothing and only reads this process's trust; never prompts.
        unsafe { AXIsProcessTrusted() != 0 }
    }

    pub(super) fn screen_capture() -> bool {
        // SAFETY: takes nothing and only reads this process's access; the preflight never prompts.
        unsafe { CGPreflightScreenCaptureAccess() != 0 }
    }

    /// `paramErr`, for a name too long to describe.
    const PARAM_ERR: i32 = -50;

    pub(super) fn automation(bundle_id: &str) -> i32 {
        let mut desc = AeDesc {
            descriptor_type: 0,
            data_handle: std::ptr::null_mut(),
        };
        let Ok(len) = isize::try_from(bundle_id.len()) else {
            return PARAM_ERR;
        };
        // SAFETY: the bytes live for the call and AECreateDesc copies them into `desc`, which
        // this function owns and disposes of below.
        let made = unsafe {
            AECreateDesc(
                TYPE_BUNDLE_ID,
                bundle_id.as_ptr().cast(),
                len,
                &raw mut desc,
            )
        };
        if made != 0 {
            return i32::from(made);
        }
        // SAFETY: `desc` was made above; `ask` is 0, so the call never shows a dialog or waits.
        let status = unsafe {
            AEDeterminePermissionToAutomateTarget(&raw const desc, WILDCARD, WILDCARD, 0)
        };
        // SAFETY: `desc` was made by AECreateDesc and is disposed of once.
        let _ = unsafe { AEDisposeDesc(&raw mut desc) };
        status
    }
}

/// Never called: `on_macos` answers nothing first.
#[cfg(not(target_os = "macos"))]
mod mac {
    pub(super) const fn accessibility() -> bool {
        false
    }

    pub(super) const fn screen_capture() -> bool {
        false
    }

    pub(super) const fn automation(_bundle_id: &str) -> i32 {
        -600
    }
}
