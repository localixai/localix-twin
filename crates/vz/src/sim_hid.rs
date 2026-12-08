//! The input messages of an iOS Simulator (docs/CONTRACT.md T61): Xcode's CoreSimulator and
//! SimulatorKit loaded by path, and SimulatorKit's C functions that build one HID message each, a
//! finger on the digitizer, a key of the keyboard page or a hardware button. Xcode 27 keeps
//! SimulatorKit in `Contents/SharedFrameworks`, earlier ones in the developer folder.

use crate::VzError;
use crate::sim::Touch;
use objc2_core_foundation::{CGPoint, CGSize};
use std::ffi::{CStr, CString, c_void};
use std::path::{Path, PathBuf};

/// CoreSimulator, the same for every Xcode.
const CORE_SIMULATOR: &str =
    "/Library/Developer/PrivateFrameworks/CoreSimulator.framework/CoreSimulator";

/// The digitizer a phone's touches go to.
const DIGITIZER: u32 = 0x32;
/// The target of the legacy hardware buttons.
const BUTTONS: u32 = 0x33;
/// NSEventType of a press, a release and a drag of the left button.
const MOUSE_DOWN: usize = 1;
const MOUSE_UP: usize = 2;
const MOUSE_DRAGGED: usize = 6;

type MouseFn =
    unsafe extern "C" fn(*const CGPoint, *const CGPoint, u32, usize, CGSize, u32) -> *mut c_void;
type KeyFn = unsafe extern "C" fn(u32, u32) -> *mut c_void;
type ButtonFn = unsafe extern "C" fn(u32, u32, u32) -> *mut c_void;

/// SimulatorKit's message builders.
pub(crate) struct Fns {
    mouse: MouseFn,
    key: KeyFn,
    button: ButtonFn,
}

fn open(path: &Path) -> Result<*mut c_void, VzError> {
    let c = CString::new(path.to_string_lossy().as_bytes())
        .map_err(|e| VzError::new(format!("a framework path: {e}")))?;
    // SAFETY: loading a framework by its path; the handle is never closed, as the process keeps
    // using it.
    let h = unsafe { libc::dlopen(c.as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL) };
    if h.is_null() {
        // SAFETY: `dlerror` after a failed `dlopen`, read at once.
        let why = unsafe { CStr::from_ptr(libc::dlerror()) }
            .to_string_lossy()
            .into_owned();
        return Err(VzError::new(format!(
            "cannot load {}: {why}",
            path.display()
        )));
    }
    Ok(h)
}

fn symbol(h: *mut c_void, name: &CStr) -> Result<*mut c_void, VzError> {
    // SAFETY: looking a symbol up in a handle `dlopen` gave.
    let p = unsafe { libc::dlsym(h, name.as_ptr()) };
    if p.is_null() {
        return Err(VzError::new(format!(
            "this Xcode's SimulatorKit has no {}",
            name.to_string_lossy()
        )));
    }
    Ok(p)
}

/// Where SimulatorKit may be for developer folder `developer`.
fn simulator_kit(developer: &Path) -> Vec<PathBuf> {
    let rel = "SimulatorKit.framework/SimulatorKit";
    let mut out = vec![developer.join("Library/PrivateFrameworks").join(rel)];
    if let Some(contents) = developer.parent() {
        out.insert(0, contents.join("SharedFrameworks").join(rel));
    }
    out
}

/// Loads both frameworks and SimulatorKit's builders.
///
/// # Errors
/// When a framework or a builder is missing.
pub(crate) fn load(developer: &Path) -> Result<Fns, VzError> {
    open(Path::new(CORE_SIMULATOR))?;
    let kit = simulator_kit(developer)
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| VzError::new(format!("no SimulatorKit in {}", developer.display())))?;
    let h = open(&kit)?;
    // SAFETY: each symbol is SimulatorKit's C function of the signature its type names, as
    // Simulator.app and Xcode call them.
    unsafe {
        Ok(Fns {
            mouse: std::mem::transmute::<*mut c_void, MouseFn>(symbol(
                h,
                c"IndigoHIDMessageForMouseNSEvent",
            )?),
            key: std::mem::transmute::<*mut c_void, KeyFn>(symbol(
                h,
                c"IndigoHIDMessageForKeyboardArbitrary",
            )?),
            button: std::mem::transmute::<*mut c_void, ButtonFn>(symbol(
                h,
                c"IndigoHIDMessageForButton",
            )?),
        })
    }
}

fn made(m: *mut c_void) -> Result<*mut c_void, VzError> {
    if m.is_null() {
        Err(VzError::new("SimulatorKit made no message"))
    } else {
        Ok(m)
    }
}

/// A finger's message at `x`, `y` (0 to 1 of the display).
pub(crate) fn touch(f: &Fns, x: f64, y: f64, phase: Touch) -> Result<*mut c_void, VzError> {
    let kind = match phase {
        Touch::Down => MOUSE_DOWN,
        Touch::Move => MOUSE_DRAGGED,
        Touch::Up => MOUSE_UP,
    };
    let at = CGPoint { x, y };
    let moved = CGPoint { x: 0.0, y: 0.0 };
    let unit = CGSize {
        width: 1.0,
        height: 1.0,
    };
    // SAFETY: the builder reads the two points and returns a message it allocated.
    made(unsafe { (f.mouse)(&at, &moved, DIGITIZER, kind, unit, 0) })
}

/// A key's message: `usage` of the keyboard page, down or up.
pub(crate) fn key(f: &Fns, usage: u32, down: bool) -> Result<*mut c_void, VzError> {
    // SAFETY: the builder takes two integers and returns a message it allocated.
    made(unsafe { (f.key)(usage, if down { 1 } else { 2 }) })
}

/// A hardware button's message.
pub(crate) fn button(f: &Fns, code: u32, down: bool) -> Result<*mut c_void, VzError> {
    // SAFETY: as for `key`.
    made(unsafe { (f.button)(code, if down { 1 } else { 2 }, BUTTONS) })
}
