//! A machine's pictures from its VNC screen (docs/CONTRACT.md T33, T68), where this macOS's framework
//! hands none over: one session of the viewer's own holds the frame, a thread hears each update of
//! it, and what the viewer is due is copied out of the frame as it is then. Slower than the
//! framework's own surfaces, and the same picture.

use crate::clock::{self, now};
use crate::emulator_boot::go;
use crate::screen::{Next, Session, Waker};
use crate::view_device::Changed;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_core::url::ScreenUrl;
use twin_vz::{Painter, Picture};

/// How long one wait for an update lasts: a screen may stand still for as long as it likes, and the
/// wait is begun again.
const STILL: Duration = Duration::from_secs(3600);
/// How long a picture waits for the frame to be whole again, as after a change of its size.
const WHOLE: Duration = Duration::from_secs(5);

/// What the session has said.
#[derive(Clone, Debug, Default)]
enum Said {
    /// No whole frame yet.
    #[default]
    Nothing,
    /// There are frames.
    Frames,
    /// The session has ended.
    Ended(Failure),
}

/// A screen being seen; dropped, its session closes.
pub(crate) struct Seen {
    session: Arc<Session>,
    waker: Waker,
    said: Arc<Mutex<Said>>,
    painter: Painter,
}

fn put(slot: &Mutex<Said>, said: Said) {
    *slot.lock().unwrap_or_else(PoisonError::into_inner) = said;
}

impl Seen {
    /// Opens the screen at `url`; `changed` hears of each update from its first whole frame on.
    ///
    /// # Errors
    /// `unreachable` or `auth` when it does not open.
    pub(crate) fn open(url: &ScreenUrl, changed: &Changed) -> Result<Self, Failure> {
        let session = Arc::new(Session::connect(url)?);
        let said = Arc::new(Mutex::new(Said::Nothing));
        let (own, slot, changed) = (Arc::clone(&session), Arc::clone(&said), Arc::clone(changed));
        go("view-screen", move || {
            let mut after = 0;
            loop {
                match own.next_frame(after, 0, now() + STILL, |_| ()) {
                    Ok(Next::Frame((), drawn)) => {
                        after = drawn;
                        put(&slot, Said::Frames);
                    }
                    Ok(Next::Timeout) => continue,
                    Ok(Next::Woken(_)) => return,
                    Err(e) => {
                        put(&slot, Said::Ended(e));
                        return changed(clock::unix_ms_f64());
                    }
                }
                changed(clock::unix_ms_f64());
            }
        });
        Ok(Self {
            waker: session.waker(),
            session,
            said,
            painter: Painter::default(),
        })
    }

    /// The frame as it is now, or none before the first.
    ///
    /// # Errors
    /// Why the session ended, or when there is no buffer for the picture.
    pub(crate) fn picture(&mut self) -> Result<Option<Picture>, Failure> {
        let said = self
            .said
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        match said {
            Said::Nothing => return Ok(None),
            Said::Ended(why) => return Err(why),
            Said::Frames => {}
        }
        let painter = &mut self.painter;
        let made = self.session.with_frame(now() + WHOLE, |f| {
            painter.picture((f.width(), f.height()), f.pixels())
        });
        match made {
            Ok(picture) => picture
                .map(Some)
                .map_err(|e| Failure::new(Code::Engine, e.to_string())),
            // The next whole frame says it changed.
            Err(e) if e.code == Code::Timeout => Ok(None),
            Err(e) => Err(e),
        }
    }
}

impl Drop for Seen {
    fn drop(&mut self) {
        self.waker.wake();
    }
}

#[cfg(test)]
#[cfg(target_os = "macos")]
#[path = "vz_view_screen_tests.rs"]
mod tests;
