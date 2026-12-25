//! An Android twin shown live (docs/CONTRACT.md T60, T68): for each viewer the emulator writes its
//! pictures, scaled for that viewer, into memory it shares with this process, and says so on a call
//! that ends when the viewer does. `emulator_hands` does a viewer's input.

use crate::android_sdk::Panel;
use crate::clock;
use crate::emulator_boot::go;
use crate::emulator_hands::AndroidHands;
use crate::grpc_curl::{self, Input as Stream, Service};
use crate::phone_control::Once;
use crate::screen_bridge::Screen;
use crate::view_device::{Changed, Device, Hands, Shot, Watch};
use std::path::PathBuf;
use std::process::Child;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_core::emulator_wire;
use twin_core::view_android::Android;
use twin_core::view_flow::Flow;
use twin_vz::Shared;

/// How long after a call ended by itself the next one is opened.
const REOPEN: Duration = Duration::from_millis(250);
/// How long a call may take to say anything: it says what the screen shows as soon as it is open.
const FIRST: Duration = Duration::from_secs(2);
/// How many calls in a row may bring nothing before the viewer is told.
const EMPTY: u32 = 8;

pub(crate) fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn engine(e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("the emulator: {e}"))
}

/// The device of an Android twin.
pub(crate) struct Phone {
    pub(crate) service: Service,
    pub(crate) input: Arc<Mutex<Stream>>,
    /// Its whole screen, for its size.
    pub(crate) screen: Arc<Screen>,
    /// Its panel as it is built.
    pub(crate) panel: Panel,
    /// How round its glass is at the corners, in its pixels.
    pub(crate) corner: u32,
    /// How it was last seen turned, in quarters.
    pub(crate) quarters: Arc<Mutex<u8>>,
    /// The viewers there have been, for the names of their files.
    pub(crate) viewers: AtomicU32,
}

/// A size's sides, the longer one across when `wide`.
pub(crate) fn laid((w, h): (u16, u16), wide: bool) -> (u32, u32) {
    let (short, long) = (u32::from(w.min(h)), u32::from(w.max(h)));
    if wide { (long, short) } else { (short, long) }
}

impl Device for Phone {
    fn os(&self) -> &'static str {
        "android"
    }

    fn scale(&self) -> f64 {
        self.panel.scale
    }

    fn corner(&self) -> u32 {
        self.corner
    }

    fn watch(&self, changed: Changed) -> Result<Box<dyn Watch>, Failure> {
        let n = self.viewers.fetch_add(1, Ordering::Relaxed);
        Ok(Box::new(Watching {
            service: self.service.clone(),
            screen: Arc::clone(&self.screen),
            wide: self.panel.wide,
            path: std::env::temp_dir()
                .join(format!("localix-twin-{}-{n}.rgba", std::process::id())),
            quarters: Arc::clone(&self.quarters),
            changed,
            call: None,
        }))
    }

    fn hands(&self) -> Result<Box<dyn Hands>, Failure> {
        Ok(Box::new(AndroidHands {
            android: Android::default(),
            service: self.service.clone(),
            input: Arc::clone(&self.input),
            screen: Arc::clone(&self.screen),
            wide: self.panel.wide,
            quarters: Arc::clone(&self.quarters),
        }))
    }
}

/// A screen being watched: one call at a time, of one size.
struct Watching {
    service: Service,
    screen: Arc<Screen>,
    wide: bool,
    /// In the user's own temporary folder: the emulator writes nowhere outside a few such.
    path: PathBuf,
    quarters: Arc<Mutex<u8>>,
    changed: Changed,
    call: Option<Call>,
}

/// A stream of pictures of one size into memory of its own.
struct Call {
    memory: Shared,
    asked: (u32, u32),
    /// The size of the picture in memory, once there is one.
    has: Arc<Mutex<Option<(u32, u32)>>>,
    /// Call after call brought nothing.
    silent: Arc<AtomicBool>,
    /// The program that carries the call, to be ended with it.
    child: Arc<Mutex<Option<Child>>>,
    over: Arc<Once>,
}

impl Drop for Call {
    fn drop(&mut self) {
        self.over.set();
        if let Some(mut c) = held(&self.child).take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl Watching {
    /// The screen's size as the device is turned now.
    fn size(&self) -> (u32, u32) {
        let side = *held(&self.quarters) % 2 == 1;
        // The whole screen's own reader may hear of a turn later than this one does.
        laid(self.screen.size(), self.wide != side)
    }

    fn open(&self, asked: (u32, u32)) -> Result<Call, Failure> {
        let (w, h) = self.screen.size();
        let len = usize::from(w) * usize::from(h) * 4;
        let memory = Shared::new(&self.path, len).map_err(engine)?;
        let call = Call {
            memory,
            asked,
            has: Arc::default(),
            silent: Arc::default(),
            child: Arc::default(),
            over: Arc::default(),
        };
        let (service, path) = (self.service.clone(), self.path.clone());
        let (has, child, over) = (
            Arc::clone(&call.has),
            Arc::clone(&call.child),
            Arc::clone(&call.over),
        );
        let (changed, quarters) = (Arc::clone(&self.changed), Arc::clone(&self.quarters));
        let silent = Arc::clone(&call.silent);
        go("view-emulator", move || {
            twin_vz::prompt();
            // The call may end while the emulator runs on, as its other ones do.
            let mut empty = 0;
            loop {
                empty += 1;
                let Ok(mut c) = service.shared(&path, asked) else {
                    return;
                };
                let out = c.stdout.take();
                let mut slot = held(&child);
                if let Some(mut last) = slot.replace(c) {
                    let _ = last.kill();
                    let _ = last.wait();
                }
                let heard = Arc::new(Once::default());
                hang_up_unless(Arc::clone(&heard), Arc::clone(&child));
                // Ended while it was being opened: whoever ended it had nothing to end yet.
                if over.wait(Duration::ZERO) {
                    heard.set();
                    if let Some(mut c) = slot.take() {
                        let _ = c.kill();
                        let _ = c.wait();
                    }
                    return;
                }
                drop(slot);
                if let Some(out) = out {
                    // A stream that says something else is opened again, as one that ended is.
                    let _ = grpc_curl::told(out, |said| {
                        empty = 0;
                        heard.set();
                        if said.size.0 == 0 || said.size.1 == 0 {
                            return;
                        }
                        *held(&quarters) = said.quarters;
                        *held(&has) = Some(said.size);
                        changed(said.made);
                    });
                }
                heard.set();
                if over.wait(REOPEN) {
                    return;
                }
                if empty >= EMPTY {
                    silent.store(true, Ordering::Relaxed);
                    return changed(clock::unix_ms_f64());
                }
            }
        });
        Ok(call)
    }
}

/// Ends the call `child` carries when nothing was `heard` of it in time, so it is opened again.
fn hang_up_unless(heard: Arc<Once>, child: Arc<Mutex<Option<Child>>>) {
    go("view-first", move || {
        if !heard.wait(FIRST)
            && let Some(c) = held(&child).as_mut()
        {
            let _ = c.kill();
        }
    });
}

impl Watch for Watching {
    fn picture(&mut self, flow: &Flow) -> Result<Option<Shot>, Failure> {
        let screen = self.size();
        let asked = emulator_wire::even_size(screen, flow.fit(screen));
        if self.call.as_ref().is_none_or(|c| c.asked != asked) {
            self.call = None;
            self.call = Some(self.open(asked)?);
            return Ok(None);
        }
        let Some(call) = &mut self.call else {
            return Ok(None);
        };
        if call.silent.load(Ordering::Relaxed) {
            return Err(engine(
                "it gives no pictures; the twin's vm/run.log says why",
            ));
        }
        let Some((w, h)) = *held(&call.has) else {
            return Ok(None);
        };
        let picture = call.memory.picture(w, h).map_err(engine)?;
        Ok(Some(Shot { picture, screen }))
    }
}

impl Drop for Watching {
    fn drop(&mut self) {
        self.call = None;
        let _ = std::fs::remove_file(&self.path);
    }
}
