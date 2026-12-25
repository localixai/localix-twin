//! How soon a thread runs when the Mac is busy.

/// Marks this thread as one a person waits on, so a picture or a key is not held up behind work in
/// the background. Elsewhere than macOS, nothing.
pub fn prompt() {
    #[cfg(target_os = "macos")]
    // SAFETY: sets the calling thread's own class; a refusal leaves it as it was.
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE, 0);
    }
}
