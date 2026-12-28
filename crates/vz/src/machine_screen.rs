//! A machine's display as the framework draws it (docs/CONTRACT.md T68): the IOSurface of each new
//! frame, handed over as the guest makes it. The framework's own view of a display gives each
//! frame's surface to its layer; here the layer is ours, keeps the surface and draws nothing, and
//! the view's window is never put on a screen. Both exist only while somebody watches. The view
//! is private to the framework (there is no public way to see a headless machine's screen), and
//! where one of its parts is missing the machine runs on and [`Unwatched`] says which: its screen is
//! then to be had over VNC.

use crate::machine::{Machine, OnQueue};
use crate::picture::{Picture, Turn};
use crate::{Unwatched, VzError};
use objc2::ffi::object_getClass;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Sel};
use objc2::{msg_send, sel};
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_io_surface::IOSurfaceRef;
use std::ffi::{CStr, c_void};
use std::ptr::NonNull;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// `NSWindowOcclusionStateVisible`.
const VISIBLE: usize = 1 << 1;
/// Where the layer keeps the pointer to its [`Board`].
const BOARD: &CStr = c"localixTwinBoard";

/// The newest frame and who hears of it.
struct Board {
    surface: Mutex<Option<OnQueue<CFRetained<IOSurfaceRef>>>>,
    changed: Box<dyn Fn() + Send + Sync>,
}

/// A machine's display being watched; dropped, the framework is asked for no more frames.
pub struct Watched {
    machine: Arc<Machine>,
    board: Arc<Board>,
    view: Option<OnQueue<Retained<AnyObject>>>,
    window: Option<OnQueue<Retained<AnyObject>>>,
}

/// The window's answer to whether it is seen: the framework slows a hidden one's frames down.
extern "C-unwind" fn seen(_: *mut AnyObject, _: Sel) -> usize {
    VISIBLE
}

/// The layer is given `contents`: a frame's surface.
extern "C-unwind" fn take(this: *mut AnyObject, _: Sel, contents: *mut AnyObject) {
    // SAFETY: `this` is a layer of the class made in `layer_class`, whose board pointer is null or
    // one `Watched::new` leaked for it, given back only once the layer is let go of.
    let board = unsafe {
        let Some(ivar) = layer_class().and_then(|c| c.instance_variable(BOARD)) else {
            return;
        };
        let Some(layer) = this.as_ref() else { return };
        (*ivar.load::<*const c_void>(layer))
            .cast::<Board>()
            .as_ref()
    };
    let (Some(board), Some(contents)) = (board, NonNull::new(contents)) else {
        return;
    };
    let Some(kind) = AnyClass::get(c"IOSurface") else {
        return;
    };
    // SAFETY: a live object; only one that is an IOSurface, toll-free an `IOSurfaceRef`, is kept.
    let surface = unsafe {
        let is: Bool = msg_send![contents.as_ref(), isKindOfClass: kind];
        // The framework may pass the surface as the Core Foundation object it is.
        let known = is.as_bool() || object_getClass(contents.as_ptr()) == std::ptr::from_ref(kind);
        known.then(|| CFRetained::retain(contents.cast::<IOSurfaceRef>()))
    };
    if let Some(surface) = surface {
        *board.surface.lock().unwrap_or_else(PoisonError::into_inner) = Some(OnQueue(surface));
        (board.changed)();
    }
}

/// The layer that keeps what it is given, made once.
fn layer_class() -> Option<&'static AnyClass> {
    static CLASS: OnceLock<Option<&'static AnyClass>> = OnceLock::new();
    *CLASS.get_or_init(|| {
        let mut c = ClassBuilder::new(c"LocalixTwinLayer", AnyClass::get(c"CALayer")?)?;
        c.add_ivar::<*const c_void>(BOARD);
        // SAFETY: `setContents:` takes an object and returns nothing, as this function does.
        unsafe {
            c.add_method(
                sel!(setContents:),
                take as extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject),
            );
        }
        Some(c.register())
    })
}

/// The window that is never shown and says it is seen, made once.
fn window_class() -> Option<&'static AnyClass> {
    static CLASS: OnceLock<Option<&'static AnyClass>> = OnceLock::new();
    *CLASS.get_or_init(|| {
        let mut c = ClassBuilder::new(c"LocalixTwinWindow", AnyClass::get(c"NSWindow")?)?;
        // SAFETY: `occlusionState` takes nothing and returns an unsigned long, as this function
        // does.
        unsafe {
            c.add_method(
                sel!(occlusionState),
                seen as extern "C-unwind" fn(*mut AnyObject, Sel) -> usize,
            );
        }
        Some(c.register())
    })
}

fn missing(what: &str) -> Unwatched {
    Unwatched::Otherwise(VzError::new(format!(
        "this macOS's framework shows a machine's screen another way: it has no {what}"
    )))
}

type Parts = (OnQueue<Retained<AnyObject>>, OnQueue<Retained<AnyObject>>);

/// A view of the display behind `framebuffer` in a window of its own, its frames going to `board`.
/// Call on the main thread.
fn parts(
    framebuffer: &OnQueue<Retained<AnyObject>>,
    board: &Arc<Board>,
) -> Result<Parts, Unwatched> {
    let view_class = AnyClass::get(c"_VZFramebufferView").ok_or_else(|| missing("view"))?;
    if !view_class.responds_to(sel!(setFramebuffer:)) {
        return Err(missing("view of a display"));
    }
    let layer_class = layer_class().ok_or_else(|| missing("layer"))?;
    let window_class = window_class().ok_or_else(|| missing("window"))?;
    let ivar = layer_class
        .instance_variable(BOARD)
        .ok_or_else(|| missing("board"))?;
    let rect = CGRect {
        origin: CGPoint { x: 0.0, y: 0.0 },
        size: CGSize {
            width: 64.0,
            height: 64.0,
        },
    };
    // SAFETY: AppKit's and the framework's documented-by-use initialisers and setters on the main
    // thread, each object alive for its calls; the window is borderless, deferred and never
    // ordered in, so none is made on the screen.
    unsafe {
        let a: Allocated<AnyObject> = msg_send![window_class, alloc];
        let window: Retained<AnyObject> = msg_send![a, initWithContentRect: rect, styleMask: 0usize, backing: 2usize, defer: Bool::YES];
        let _: () = msg_send![&*window, setReleasedWhenClosed: Bool::NO];
        let layer: Retained<AnyObject> = msg_send![layer_class, new];
        *ivar.load_ptr::<*const c_void>(&layer) = Arc::as_ptr(board).cast();
        let a: Allocated<AnyObject> = msg_send![view_class, alloc];
        let view: Retained<AnyObject> = msg_send![a, initWithFrame: rect];
        let _: () = msg_send![&*view, setLayer: &*layer];
        let _: () = msg_send![&*view, setWantsLayer: Bool::YES];
        let _: () = msg_send![&*window, setContentView: &*view];
        let _: () = msg_send![&*view, setFramebuffer: &*framebuffer.0];
        Ok((OnQueue(view), OnQueue(window)))
    }
}

impl Machine {
    /// The machine's first display.
    fn display(&self) -> Result<OnQueue<Retained<AnyObject>>, Unwatched> {
        let first = self.on_queue(|vm| {
            // SAFETY: on the machine's queue: whether it answers this, asked of any object.
            let knows: Bool = unsafe { msg_send![vm, respondsToSelector: sel!(graphicsDevices)] };
            if !knows.as_bool() {
                return Some(None);
            }
            // SAFETY: on the machine's queue: its first graphics device and that one's first
            // display.
            let display = unsafe {
                let devices: Retained<AnyObject> = msg_send![vm, graphicsDevices];
                let device: Option<Retained<AnyObject>> = msg_send![&*devices, firstObject];
                let displays: Retained<AnyObject> = msg_send![&*device?, displays];
                let display: Option<Retained<AnyObject>> = msg_send![&*displays, firstObject];
                display?
            };
            Some(Some(OnQueue(display)))
        });
        first
            .ok_or(Unwatched::NoDisplay)?
            .ok_or_else(|| missing("list of displays"))
    }

    /// The framework's own object behind `display`, which draws it.
    fn framebuffer(
        &self,
        display: &OnQueue<Retained<AnyObject>>,
    ) -> Option<OnQueue<Retained<AnyObject>>> {
        self.on_queue(|_| {
            let ivar = AnyClass::get(c"VZGraphicsDisplay")?.instance_variable(c"_framebuffer")?;
            // SAFETY: an ivar of that name in the display's own class, an object or null, read
            // where it lies.
            let raw = unsafe {
                Retained::as_ptr(&display.0)
                    .cast::<u8>()
                    .offset(ivar.offset())
                    .cast::<*mut AnyObject>()
                    .read()
            };
            // SAFETY: as above: retained while the display that holds it is.
            unsafe { Retained::retain(raw) }.map(OnQueue)
        })
    }

    /// Watches the machine's display: `changed` is called at each new frame, on the main thread.
    ///
    /// # Errors
    /// [`Unwatched`]: the machine has no display, or this macOS shows it another way.
    pub fn watch(
        self: &Arc<Self>,
        changed: impl Fn() + Send + Sync + 'static,
    ) -> Result<Watched, Unwatched> {
        let display = self.display()?;
        let framebuffer = self
            .framebuffer(&display)
            .ok_or_else(|| missing("picture of a display"))?;
        let board = Arc::new(Board {
            surface: Mutex::new(None),
            changed: Box::new(changed),
        });
        let made: Option<Result<Parts, Unwatched>> =
            self.on_queue(|_| Some(parts(&framebuffer, &board)));
        let (view, window) = made.ok_or_else(|| missing("view"))??;
        Ok(Watched {
            machine: Arc::clone(self),
            board,
            view: Some(view),
            window: Some(window),
        })
    }
}

impl Watched {
    /// The newest frame, or none before the first.
    ///
    /// # Errors
    /// When it cannot be handed on.
    pub fn picture(&self) -> Result<Option<Picture>, VzError> {
        let held = self
            .board
            .surface
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        held.as_ref()
            .map(|s| Picture::of_surface(&s.0, Turn::None))
            .transpose()
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        let (view, window) = (self.view.take(), self.window.take());
        self.machine.on_queue(move |_| {
            if let Some(view) = &view {
                // SAFETY: on the main thread. The layer forgets the board before the board goes,
                // whoever else still holds the layer.
                unsafe {
                    let none: Option<&AnyObject> = None;
                    let _: () = msg_send![&*view.0, setFramebuffer: none];
                    let layer: Option<Retained<AnyObject>> = msg_send![&*view.0, layer];
                    let ivar = layer_class().and_then(|c| c.instance_variable(BOARD));
                    if let (Some(layer), Some(ivar)) = (layer, ivar) {
                        *ivar.load_ptr::<*const c_void>(&layer) = std::ptr::null();
                    }
                }
            }
            drop((view, window));
        });
    }
}
