//! A `vz` twin shown live (docs/CONTRACT.md T12, T68): each frame of the machine's display goes to
//! the encoder as the framework hands it over, and a viewer's input goes through the machine's own
//! screen, as every other client's does (T33). Where this macOS hands no frames over, in words or by
//! giving none, the pictures come from that screen too (`vz_view_screen`).

use crate::clock;
use crate::emulator_boot::go;
use crate::phone_control::Once;
use crate::screen::Session;
use crate::view_device::{Changed, Device, Hands, Shot, Watch};
use crate::vz_view_screen::Seen;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use twin_core::bundle::Bundle;
use twin_core::code::{Code, Failure};
use twin_core::record::Os;
use twin_core::rfb_wire;
use twin_core::url::ScreenUrl;
use twin_core::view_desktop::{Desktop, Do};
use twin_core::view_flow::Flow;
use twin_core::view_wire::Input;
use twin_vz::{Machine, Unwatched, Watched};

fn engine(e: &twin_vz::VzError) -> Failure {
    Failure::new(Code::Engine, e.to_string())
}

/// The computer of a `vz` twin.
pub(crate) struct Computer {
    pub(crate) machine: Arc<Machine>,
    pub(crate) screen: ScreenUrl,
    /// Its OS, as the contract spells it.
    pub(crate) os: &'static str,
    /// Its pixels a point.
    pub(crate) scale: f64,
    /// Its pictures come from its VNC screen, whatever the framework can do.
    pub(crate) by_screen: bool,
    /// The size of its last picture, which the input's own session does not hear change.
    pub(crate) size: Size,
}

/// The size of the display, once a picture has told it.
pub(crate) type Size = Arc<Mutex<Option<(u32, u32)>>>;

impl Device for Computer {
    fn os(&self) -> &'static str {
        self.os
    }

    fn scale(&self) -> f64 {
        self.scale
    }

    fn watch(&self, changed: Changed) -> Result<Box<dyn Watch>, Failure> {
        Ok(Box::new(Watching {
            eye: self.eye(&changed)?,
            changed,
            screen: self.screen.clone(),
            size: Arc::clone(&self.size),
        }))
    }

    fn hands(&self) -> Result<Box<dyn Hands>, Failure> {
        let session = Session::connect(&self.screen)?;
        Ok(Box::new(ScreenHands {
            desktop: Desktop::new(session.keymap()),
            screen: self.screen.clone(),
            session,
            size: Arc::clone(&self.size),
        }))
    }
}

/// How long the framework may take to hand over the first frame: it has one as soon as it is asked.
const FIRST: Duration = Duration::from_secs(2);

/// Where a viewer's pictures come from.
enum Eye {
    /// The framework, as the guest makes them; whether it has given none in time.
    Framework(Watched, Arc<AtomicBool>),
    /// The machine's VNC screen.
    Screen(Seen),
}

impl Computer {
    fn eye(&self, changed: &Changed) -> Result<Eye, Failure> {
        if self.by_screen {
            return Seen::open(&self.screen, changed).map(Eye::Screen);
        }
        let (heard, silent) = (Arc::new(Once::default()), Arc::new(AtomicBool::new(false)));
        let (first, tell) = (Arc::clone(&heard), Arc::clone(changed));
        let watched = self.machine.watch(move || {
            first.set();
            tell(clock::unix_ms_f64());
        });
        match watched {
            Ok(watched) => {
                let (given, tell) = (Arc::clone(&silent), Arc::clone(changed));
                go("view-first", move || {
                    if !heard.wait(FIRST) {
                        given.store(true, Ordering::Relaxed);
                        tell(clock::unix_ms_f64());
                    }
                });
                Ok(Eye::Framework(watched, silent))
            }
            Err(Unwatched::NoDisplay) => Err(Failure::new(
                Code::Engine,
                "this machine was made with no display: there is no screen to show",
            )),
            Err(Unwatched::Otherwise(why)) => {
                by_screen(&why.to_string());
                Seen::open(&self.screen, changed).map(Eye::Screen)
            }
        }
    }
}

/// Writes in the runner's log why the pictures come from the VNC screen.
fn by_screen(why: &str) {
    let _ = writeln!(
        std::io::stderr(),
        "view: {why}; its pictures come from its VNC screen"
    );
}

struct Watching {
    eye: Eye,
    changed: Changed,
    screen: ScreenUrl,
    size: Size,
}

impl Watch for Watching {
    fn picture(&mut self, _: &Flow) -> Result<Option<Shot>, Failure> {
        let mut picture = match &mut self.eye {
            Eye::Framework(watched, _) => watched.picture().map_err(|e| engine(&e))?,
            Eye::Screen(seen) => seen.picture()?,
        };
        if picture.is_none()
            && let Eye::Framework(_, silent) = &self.eye
            && silent.load(Ordering::Relaxed)
        {
            by_screen("this macOS's framework hands over no frames");
            let mut seen = Seen::open(&self.screen, &self.changed)?;
            picture = seen.picture()?;
            self.eye = Eye::Screen(seen);
        }
        if let Some(p) = &picture {
            *self.size.lock().unwrap_or_else(PoisonError::into_inner) = Some(p.size());
        }
        Ok(picture.map(|picture| Shot {
            screen: picture.size(),
            picture,
        }))
    }
}

/// One viewer's hands on the machine, through a session of their own.
struct ScreenHands {
    desktop: Desktop,
    screen: ScreenUrl,
    session: Session,
    size: Size,
}

impl ScreenHands {
    fn all(&self, what: Vec<Do>) -> Result<(), Failure> {
        what.into_iter().try_for_each(|d| match d {
            Do::Keys(keys) => self.session.send_keys(&keys),
            Do::Point(points) => {
                let bytes: Vec<u8> = points
                    .iter()
                    .flat_map(|p| rfb_wire::pointer_event(p.mask, p.x, p.y))
                    .collect();
                self.session.send(&bytes)
            }
        })
    }
}

impl Hands for ScreenHands {
    fn act(&mut self, input: Input) -> Result<(), Failure> {
        if !self.session.alive() {
            self.session = Session::connect(&self.screen)?;
        }
        let shown = *self.size.lock().unwrap_or_else(PoisonError::into_inner);
        let size = shown.unwrap_or_else(|| self.session.size());
        let what = self.desktop.act(input, size)?;
        self.all(what)
    }
}

impl Drop for ScreenHands {
    fn drop(&mut self) {
        let what = self.desktop.leave();
        // Nobody is left to tell.
        let _ = self.all(what);
    }
}

/// The computer `machine` is, made of `bundle` and with its screen at `screen`, from which its
/// pictures come too when `by_screen`.
///
/// # Errors
/// `usage` for a screen that is no address.
pub(crate) fn computer(
    machine: &Arc<Machine>,
    bundle: &Bundle,
    (screen, by_screen): (&str, bool),
) -> Result<Computer, Failure> {
    let os = bundle.os();
    // macOS draws two pixels a point from this density on.
    let retina = os == Os::Macos && bundle.display.ppi >= 144;
    Ok(Computer {
        machine: Arc::clone(machine),
        screen: ScreenUrl::parse(screen)?,
        os: os.as_str(),
        scale: if retina { 2.0 } else { 1.0 },
        by_screen,
        size: Size::default(),
    })
}
