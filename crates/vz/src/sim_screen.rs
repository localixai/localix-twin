//! An iOS Simulator device's display as CoreSimulator shows it (docs/CONTRACT.md T61, T68): the
//! IOSurface it draws into, which stays the same one while the device runs, how far the device is
//! turned, and a word each time any of it changes. Whoever watches is told on the framework's
//! queue; the surface is read where it is.

use crate::VzError;
use crate::picture::{Picture, Turn};
use block2::{ManualBlockEncoding, RcBlock};
use dispatch2::{DispatchQueue, DispatchRetained};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{msg_send, sel};
use objc2_core_foundation::CFRetained;
use objc2_foundation::{NSArray, NSUUID};
use objc2_io_surface::{IOSurfaceLockOptions, IOSurfaceRef};
use std::collections::BTreeMap;
use std::ffi::{CStr, c_void};
use std::ptr::NonNull;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The signature of a block taking the changed rectangles, `void (^)(NSArray *)`: the display is
/// a remote proxy, and XPC forwards only a block that says its signature.
struct ChangeBlock;
// SAFETY: the string is the Objective-C type encoding of `void (^)(NSArray *)` on 64 bits.
unsafe impl ManualBlockEncoding for ChangeBlock {
    type Arguments = (*mut NSArray,);
    type Return = ();
    const ENCODING_CSTR: &'static CStr = c"v16@?0@\"NSArray\"8";
}

/// The signature of a word with nothing beside it, `void (^)(void)`.
struct WordBlock;
// SAFETY: the Objective-C type encoding of `void (^)(void)` on 64 bits.
unsafe impl ManualBlockEncoding for WordBlock {
    type Arguments = ();
    type Return = ();
    const ENCODING_CSTR: &'static CStr = c"v8@?0";
}

/// The signature of a block taking the display's two surfaces, plain and cut to the screen's
/// shape, `void (^)(IOSurface *, IOSurface *)`.
struct SurfacesBlock;
// SAFETY: the Objective-C type encoding of `void (^)(IOSurface *, IOSurface *)` on 64 bits.
unsafe impl ManualBlockEncoding for SurfacesBlock {
    type Arguments = (*mut AnyObject, *mut AnyObject);
    type Return = ();
    const ENCODING_CSTR: &'static CStr = c"v24@?0@\"IOSurface\"8@\"IOSurface\"16";
}

/// The size of a frame [`Display::copy`] copied, in BGRA pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
    /// Bytes from one row to the next in the copy.
    pub stride: usize,
}

/// What is told of each change.
type Watcher = Arc<dyn Fn() + Send + Sync>;

/// The display as it last said it is, and who watches it.
#[derive(Default)]
struct Shown {
    surface: Option<Surface>,
    turn: Turn,
    watchers: BTreeMap<u64, Watcher>,
    next: u64,
}

/// A surface of the simulator's.
struct Surface(CFRetained<IOSurfaceRef>);
// SAFETY: an IOSurface is a Core Foundation object made to be shared across processes; it is
// retained, released, locked and read from any thread.
unsafe impl Send for Surface {}

fn lock(shown: &Mutex<Shown>) -> MutexGuard<'_, Shown> {
    shown.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Tells every watcher, with nothing held.
fn tell(shown: &Mutex<Shown>) {
    let all: Vec<Watcher> = lock(shown).watchers.values().cloned().collect();
    for w in all {
        w();
    }
}

/// A device's main display.
pub(crate) struct Display {
    proxy: Retained<AnyObject>,
    shown: Arc<Mutex<Shown>>,
    /// The queue the words come on.
    _queue: DispatchRetained<DispatchQueue>,
}

// SAFETY: the proxy is CoreSimulator's, which talks to the simulator over XPC and may be messaged
// from any thread; what the display last said is behind its own mutex.
unsafe impl Send for Display {}
// SAFETY: as above.
unsafe impl Sync for Display {}

/// The surface behind a pointer of the framework's, retained.
fn surface(raw: *const AnyObject) -> Option<Surface> {
    let raw = NonNull::new(raw.cast_mut())?.cast::<IOSurfaceRef>();
    // SAFETY: an IOSurface object is toll-free an `IOSurfaceRef`, and alive for this call.
    Some(Surface(unsafe { CFRetained::retain(raw) }))
}

/// How far the device is turned, by its interface: 3 is the content's top at the panel's left, 4 at
/// its right.
fn turn(proxy: &AnyObject) -> Turn {
    // SAFETY: a screen's properties and their interface orientation, an unsigned number.
    let said: u32 = unsafe {
        let properties: Option<Retained<AnyObject>> = msg_send![proxy, screenProperties];
        properties.map_or(0, |p| msg_send![&*p, uiOrientation])
    };
    match said {
        2 => Turn::Half,
        3 => Turn::Right,
        4 => Turn::Left,
        _ => Turn::None,
    }
}

impl Display {
    /// Follows the display behind `proxy`.
    ///
    /// # Errors
    /// When it has no surface to show.
    pub(crate) fn new(proxy: Retained<AnyObject>) -> Result<Self, VzError> {
        let me = Self {
            proxy,
            shown: Arc::default(),
            _queue: DispatchQueue::new("ai.localix.twin.sim-screen", None),
        };
        // SAFETY: the display's framebuffer, an IOSurface or nothing.
        let first: Option<Retained<AnyObject>> =
            unsafe { msg_send![&*me.proxy, framebufferSurface] };
        lock(&me.shown).surface = first.and_then(|s| surface(Retained::as_ptr(&s)));
        me.register();
        if lock(&me.shown).surface.is_none() {
            return Err(VzError::new("the simulator's display has no surface"));
        }
        Ok(me)
    }

    /// Hears of every change; the display keeps the blocks for as long as the device runs.
    fn register(&self) {
        let id = NSUUID::new();
        let shown = Arc::clone(&self.shown);
        let registers = sel!(
            registerScreenCallbacksWithUUID:callbackQueue:frameCallback:surfacesChangedCallback:propertiesChangedCallback:
        );
        if !crate::sim::answers(&self.proxy, registers) {
            // An Xcode before screens: its display says what changed and is never turned here.
            let block =
                RcBlock::with_encoding::<_, _, _, ChangeBlock>(move |_: *mut NSArray| tell(&shown));
            // SAFETY: registering a block, which the display copies.
            unsafe {
                let _: () = msg_send![&*self.proxy, registerCallbackWithUUID: &*id, damageRectanglesCallback: &*block];
            }
            return;
        }
        let frame = RcBlock::with_encoding::<_, _, _, WordBlock>(move || tell(&shown));
        let shown = Arc::clone(&self.shown);
        let surfaces = RcBlock::with_encoding::<_, _, _, SurfacesBlock>(
            move |plain: *mut AnyObject, _: *mut AnyObject| {
                if let Some(s) = surface(plain) {
                    lock(&shown).surface = Some(s);
                    tell(&shown);
                }
            },
        );
        let (shown, proxy) = (Arc::clone(&self.shown), self.proxy.clone());
        let properties = RcBlock::with_encoding::<_, _, _, WordBlock>(move || {
            let now = turn(&proxy);
            let before = std::mem::replace(&mut lock(&shown).turn, now);
            if before != now {
                tell(&shown);
            }
        });
        lock(&self.shown).turn = turn(&self.proxy);
        // SAFETY: registering three blocks, which the display copies, on a queue it retains.
        unsafe {
            let _: () = msg_send![&*self.proxy, registerScreenCallbacksWithUUID: &*id,
                callbackQueue: &*self._queue, frameCallback: &*frame,
                surfacesChangedCallback: &*surfaces, propertiesChangedCallback: &*properties];
        }
    }

    /// Calls `f` each time the picture changes, until [`Display::unwatch`] of what this returns.
    pub(crate) fn watch(&self, f: impl Fn() + Send + Sync + 'static) -> u64 {
        let mut shown = lock(&self.shown);
        shown.next += 1;
        let id = shown.next;
        shown.watchers.insert(id, Arc::new(f));
        id
    }

    /// Ends a watch.
    pub(crate) fn unwatch(&self, id: u64) {
        lock(&self.shown).watchers.remove(&id);
    }

    /// How far the device is turned.
    pub(crate) fn turn(&self) -> Turn {
        lock(&self.shown).turn
    }

    /// The device's pixels a point.
    pub(crate) fn scale(&self) -> f64 {
        if !crate::sim::answers(&self.proxy, sel!(screenProperties)) {
            return 1.0;
        }
        // SAFETY: a screen's properties, its mode and the mode's scale, a double.
        let said: f64 = unsafe {
            let properties: Option<Retained<AnyObject>> = msg_send![&*self.proxy, screenProperties];
            let mode: Option<Retained<AnyObject>> =
                properties.and_then(|p| msg_send![&*p, currentMode]);
            mode.map_or(1.0, |m| msg_send![&*m, preferredUIScale])
        };
        if said.is_finite() && said >= 1.0 {
            said
        } else {
            1.0
        }
    }

    fn surface(&self) -> Result<CFRetained<IOSurfaceRef>, VzError> {
        lock(&self.shown)
            .surface
            .as_ref()
            .map(|s| s.0.clone())
            .ok_or_else(|| VzError::new("the simulator's display has no surface"))
    }

    /// The picture it shows, the surface itself.
    pub(crate) fn picture(&self) -> Result<Picture, VzError> {
        Picture::of_surface(&*self.surface()?, self.turn())
    }

    /// Copies the picture it shows into `out` as BGRA rows.
    pub(crate) fn copy(&self, out: &mut Vec<u8>) -> Result<Frame, VzError> {
        let surface = self.surface()?;
        let stride = surface.bytes_per_row();
        let (width, height) = (surface.width(), surface.height());
        out.clear();
        // SAFETY: the surface is locked for reading while its memory, `stride` bytes a row, is
        // copied, and unlocked after.
        unsafe {
            if surface.lock(IOSurfaceLockOptions::ReadOnly, std::ptr::null_mut()) != 0 {
                return Err(VzError::new("cannot lock the simulator's surface"));
            }
            let base: NonNull<c_void> = surface.base_address();
            let len = stride.saturating_mul(height);
            out.extend_from_slice(std::slice::from_raw_parts(base.as_ptr().cast::<u8>(), len));
            surface.unlock(IOSurfaceLockOptions::ReadOnly, std::ptr::null_mut());
        }
        let side = |n: usize| u32::try_from(n).unwrap_or(0);
        Ok(Frame {
            width: side(width),
            height: side(height),
            stride,
        })
    }
}
