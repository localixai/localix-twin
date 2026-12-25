//! Whether this Mac's screen is locked, which decides whether a saved machine can be restored:
//! its key is in the Secure Enclave, given only to an unlocked session (docs/CONTRACT.md T65).

/// Whether the session's screen is locked. A process outside a graphical session cannot tell,
/// and is answered `false`; so is every process elsewhere than macOS.
#[must_use]
pub fn screen_locked() -> bool {
    #[cfg(target_os = "macos")]
    return mac::locked();
    #[cfg(not(target_os = "macos"))]
    return false;
}

#[cfg(target_os = "macos")]
mod mac {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSDictionary, NSNumber, NSString};

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        /// A `CFDictionary`, toll-free bridged to `NSDictionary`, owned by the caller; null
        /// outside a graphical session.
        fn CGSessionCopyCurrentDictionary() -> *mut NSDictionary<NSString, AnyObject>;
    }

    pub(super) fn locked() -> bool {
        // SAFETY: takes nothing; the dictionary it returns, when not null, is ours to release.
        let session = unsafe { Retained::from_raw(CGSessionCopyCurrentDictionary()) };
        session
            .and_then(|d| d.objectForKey(&NSString::from_str("CGSSessionScreenIsLocked")))
            .and_then(|v| v.downcast::<NSNumber>().ok())
            .is_some_and(|n| n.as_bool())
    }
}
