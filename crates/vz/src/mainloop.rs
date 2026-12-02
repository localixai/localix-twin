//! The main thread's run loop. The framework delivers some of a machine's work (its display, its
//! delegate) through the main queue, so the process becomes an application that never shows
//! (activation policy prohibited), the machine lives on the main queue, the caller's work runs on
//! a thread of its own, and the main thread serves the run loop until the work is done.

use crate::VzError;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use objc2_core_foundation::{CFRunLoop, kCFRunLoopDefaultMode};
use std::sync::mpsc::channel;

/// How long the main thread sleeps in the run loop before looking whether the work is done; the
/// work also stops the run loop when it ends, so this only bounds a missed wake-up.
const SLICE: f64 = 0.5;

/// Runs `work` on a thread while this thread, which must be the process's main thread, serves the
/// run loop; returns what the work returned.
///
/// # Errors
/// When this is not the main thread, the work's thread cannot start, or it panicked.
pub fn run_on_main<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, VzError> {
    let mtm = MainThreadMarker::new()
        .ok_or_else(|| VzError::new("the machine must be run from the main thread"))?;
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Prohibited);
    app.finishLaunching();
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("twin-vm-work".into())
        .spawn(move || {
            let _ = tx.send(work());
            if let Some(main) = CFRunLoop::main() {
                main.stop();
            }
        })
        .map_err(|e| VzError::new(format!("cannot start the machine's thread: {e}")))?;
    loop {
        match rx.try_recv() {
            Ok(r) => return Ok(r),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                return Err(VzError::new("the machine's thread ended without an answer"));
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
        // SAFETY: reading an immutable framework constant.
        let mode = unsafe { kCFRunLoopDefaultMode };
        CFRunLoop::run_in_mode(mode, SLICE, false);
    }
}
