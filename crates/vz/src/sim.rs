//! A booted iOS Simulator device driven from the host (docs/CONTRACT.md T61): Xcode's private
//! CoreSimulator finds the device in a device set and its display (`sim_screen`), and SimulatorKit's
//! legacy HID client delivers touches, keys and buttons. The device must have been booted with no
//! Device Hub attached (Device Hub's HID daemon makes iOS 27 drop this input).

use crate::VzError;
use crate::objc::{describe, string};
use crate::picture::{Picture, Turn};
use crate::sim_hid::{self, Fns};
use crate::sim_screen::{Display, Frame};
use crate::sim_turn::{self, Held};
use block2::{ManualBlockEncoding, RcBlock};
use dispatch2::{DispatchQueue, DispatchRetained};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{msg_send, sel};
use objc2_foundation::{NSArray, NSError, NSUUID};
use std::ffi::CStr;
use std::ffi::c_void;
use std::path::Path;
use std::sync::Mutex;
use std::sync::mpsc::channel;
use std::time::Duration;

/// How long a delivered input event may take to be acknowledged.
const DELIVERY: Duration = Duration::from_secs(3);

/// The signature of a completion, `void (^)(NSError *)`.
struct DoneBlock;
// SAFETY: the Objective-C type encoding of `void (^)(NSError *)` on 64 bits.
unsafe impl ManualBlockEncoding for DoneBlock {
    type Arguments = (*mut NSError,);
    type Return = ();
    const ENCODING_CSTR: &'static CStr = c"v16@?0@\"NSError\"8";
}

/// A finger's phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    /// It touches.
    Down,
    /// It moves while touching.
    Move,
    /// It lifts.
    Up,
}

/// The device's input: apart from its display, so a picture never waits for a finger.
struct Hid {
    client: Retained<AnyObject>,
    queue: DispatchRetained<DispatchQueue>,
    fns: Fns,
}

// SAFETY: SimulatorKit's HID client talks to the simulator over XPC and may be called from any
// thread; every call is made with the mutex around it held, one at a time.
unsafe impl Send for Hid {}

/// The device itself, for what is asked of it by name.
struct Device(Retained<AnyObject>);
// SAFETY: CoreSimulator's device is a proxy that may be messaged from any thread.
unsafe impl Send for Device {}
// SAFETY: as above.
unsafe impl Sync for Device {}

/// One booted device.
pub struct Simulator {
    hid: Mutex<Hid>,
    display: Display,
    device: Device,
}

fn fail(what: &str, e: &NSError) -> VzError {
    VzError::new(format!("{what}: {}", describe(e)))
}

fn class(name: &CStr) -> Result<&'static AnyClass, VzError> {
    AnyClass::get(name).ok_or_else(|| {
        VzError::new(format!(
            "Xcode has no {}: this Xcode is not supported",
            name.to_string_lossy()
        ))
    })
}

/// Whether `obj` answers `selector`.
pub(crate) fn answers(obj: &AnyObject, selector: objc2::runtime::Sel) -> bool {
    // SAFETY: `respondsToSelector:` is NSObject's, answered by every object and proxy.
    let r: Bool = unsafe { msg_send![obj, respondsToSelector: selector] };
    r.as_bool()
}

/// The device `udid` in the device set at `set`, with `developer` the Xcode developer folder.
fn device(developer: &Path, set: &Path, udid: &str) -> Result<Retained<AnyObject>, VzError> {
    let ctx_class = class(c"SimServiceContext")?;
    // SAFETY: CoreSimulator's documented-by-use class method, an NSString and an error out.
    let ctx: Retained<AnyObject> = unsafe {
        msg_send![ctx_class, sharedServiceContextForDeveloperDir: &*string(&developer.to_string_lossy()), error: _]
    }
    .map_err(|e| fail("CoreSimulator", &e))?;
    // SAFETY: as above, on the context just made.
    let devices: Retained<AnyObject> =
        unsafe { msg_send![&ctx, deviceSetWithPath: &*string(&set.to_string_lossy()), error: _] }
            .map_err(|e| fail("the device set", &e))?;
    // SAFETY: the set's array of devices, each with its UDID as an NSUUID.
    let all: Retained<NSArray<AnyObject>> = unsafe { msg_send![&devices, availableDevices] };
    for d in &all {
        // SAFETY: a device's `UDID`, an NSUUID.
        let id: Retained<NSUUID> = unsafe { msg_send![&*d, UDID] };
        if id.UUIDString().to_string().eq_ignore_ascii_case(udid) {
            return Ok(d);
        }
    }
    Err(VzError::new(format!(
        "no simulator device {udid} in {}",
        set.display()
    )))
}

/// The device's main display: the IO port whose descriptor renders to an IOSurface and is of
/// display class 0.
fn main_display(device: &AnyObject) -> Result<Retained<AnyObject>, VzError> {
    // SAFETY: the device's IO client and its ports, remote proxies answering by message only.
    let io: Retained<AnyObject> = unsafe { msg_send![device, io] };
    // SAFETY: as above.
    let ports: Retained<NSArray<AnyObject>> = unsafe { msg_send![&io, ioPorts] };
    for port in &ports {
        if !answers(&port, sel!(descriptor)) {
            continue;
        }
        // SAFETY: a port's descriptor, which it answers as checked above.
        let d: Option<Retained<AnyObject>> = unsafe { msg_send![&*port, descriptor] };
        let Some(d) = d else { continue };
        if !answers(&d, sel!(framebufferSurface)) || !answers(&d, sel!(state)) {
            continue;
        }
        // SAFETY: a display descriptor's state and its class, as checked above.
        let state: Retained<AnyObject> = unsafe { msg_send![&d, state] };
        if answers(&state, sel!(displayClass)) {
            // SAFETY: as above; an NSUInteger.
            let class: usize = unsafe { msg_send![&state, displayClass] };
            if class == 0 {
                return Ok(d);
            }
        }
    }
    Err(VzError::new("the simulator shows no main display yet"))
}

impl Simulator {
    /// Opens booted device `udid` of the device set at `set`, with `developer` Xcode's developer
    /// folder (what `xcode-select -p` prints).
    ///
    /// # Errors
    /// When Xcode's frameworks or their parts are missing, the device is not in the set, or it
    /// shows no display yet.
    pub fn open(developer: &Path, set: &Path, udid: &str) -> Result<Self, VzError> {
        let fns = sim_hid::load(developer)?;
        let device = device(developer, set, udid)?;
        let display = main_display(&device)?;
        let hid_class = class(c"_TtC12SimulatorKit24SimDeviceLegacyHIDClient")?;
        // SAFETY: allocating and initialising SimulatorKit's HID client for the device.
        let hid: Retained<AnyObject> = unsafe {
            let raw: objc2::rc::Allocated<AnyObject> = msg_send![hid_class, alloc];
            msg_send![raw, initWithDevice: &*device, error: _]
        }
        .map_err(|e| fail("the simulator's HID client", &e))?;
        let queue = DispatchQueue::new("ai.localix.twin.sim", None);
        Ok(Self {
            hid: Mutex::new(Hid {
                client: hid,
                queue,
                fns,
            }),
            display: Display::new(display)?,
            device: Device(device),
        })
    }

    fn hid(&self) -> std::sync::MutexGuard<'_, Hid> {
        self.hid
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Copies the display's current picture into `out` as BGRA rows.
    ///
    /// # Errors
    /// When the display has no surface or it cannot be locked.
    pub fn frame(&self, out: &mut Vec<u8>) -> Result<Frame, VzError> {
        self.display.copy(out)
    }

    /// The display's current picture, its own surface.
    ///
    /// # Errors
    /// When the display has no surface.
    pub fn picture(&self) -> Result<Picture, VzError> {
        self.display.picture()
    }

    /// How far the device is turned.
    #[must_use]
    pub fn turn(&self) -> Turn {
        self.display.turn()
    }

    /// The device's pixels a point.
    #[must_use]
    pub fn scale(&self) -> f64 {
        self.display.scale()
    }

    /// Calls `f` each time the display's picture changes, on a queue of the framework's, until
    /// [`Simulator::unwatch`] of what this returns.
    pub fn watch(&self, f: impl Fn() + Send + Sync + 'static) -> u64 {
        self.display.watch(f)
    }

    /// Ends a watch.
    pub fn unwatch(&self, id: u64) {
        self.display.unwatch(id);
    }

    /// A finger at `x`, `y`, each 0 to 1 of the display from its top left corner.
    ///
    /// # Errors
    /// When the message cannot be made or the simulator does not take it.
    pub fn touch(&self, x: f64, y: f64, phase: Touch) -> Result<(), VzError> {
        let inner = self.hid();
        let m = sim_hid::touch(&inner.fns, (x, y), None, phase)?;
        deliver(&inner, m)
    }

    /// Two fingers at once, each at its place as in [`Simulator::touch`].
    ///
    /// # Errors
    /// As for [`Simulator::touch`].
    pub fn pinch(&self, a: (f64, f64), b: (f64, f64), phase: Touch) -> Result<(), VzError> {
        let inner = self.hid();
        let m = sim_hid::touch(&inner.fns, a, Some(b), phase)?;
        deliver(&inner, m)
    }

    /// Louder, or quieter, pressed or released.
    ///
    /// # Errors
    /// As for [`Simulator::touch`].
    pub fn volume(&self, up: bool, down: bool) -> Result<(), VzError> {
        let inner = self.hid();
        let m = sim_hid::volume(&inner.fns, up, down)?;
        deliver(&inner, m)
    }

    /// Tells the device which way it is held; an app that cannot turn stays as it is.
    ///
    /// # Errors
    /// When the device does not take it.
    pub fn hold(&self, held: Held) -> Result<(), VzError> {
        sim_turn::hold(&self.device.0, held)
    }

    /// A key of the USB HID keyboard page, `usage`, pressed or released.
    ///
    /// # Errors
    /// As for [`Simulator::touch`].
    pub fn key(&self, usage: u32, down: bool) -> Result<(), VzError> {
        let inner = self.hid();
        let m = sim_hid::key(&inner.fns, usage, down)?;
        deliver(&inner, m)
    }

    /// A hardware button (0 home, 1 lock) pressed or released.
    ///
    /// # Errors
    /// As for [`Simulator::touch`].
    pub fn button(&self, code: u32, down: bool) -> Result<(), VzError> {
        let inner = self.hid();
        let m = sim_hid::button(&inner.fns, code, down)?;
        deliver(&inner, m)
    }
}

/// Sends message `m` (which SimulatorKit frees) and waits until it was taken.
fn deliver(inner: &Hid, m: *mut c_void) -> Result<(), VzError> {
    let (tx, rx) = channel::<Option<String>>();
    let done = RcBlock::with_encoding::<_, _, _, DoneBlock>(move |e: *mut NSError| {
        // SAFETY: the error the client hands its completion, or null.
        let said = unsafe { e.as_ref() }.map(describe);
        let _ = tx.send(said);
    });
    // SAFETY: `m` is a message SimulatorKit made and frees once sent (`freeWhenDone`); the
    // queue and the block outlive the call, the block until it ran or this function returned.
    unsafe {
        let _: () = msg_send![&*inner.client, sendWithMessage: m, freeWhenDone: Bool::YES, completionQueue: &*inner.queue, completion: &*done];
    }
    match rx.recv_timeout(DELIVERY) {
        Ok(None) => Ok(()),
        Ok(Some(e)) => Err(VzError::new(format!("the simulator refused input: {e}"))),
        Err(_) => Err(VzError::new("the simulator did not take the input")),
    }
}
