//! The operations of the contract over a store, its engines and screen sessions
//! (docs/CONTRACT.md §3): what the command line and the MCP server both call. Sessions are kept
//! while this value lives, so a long-lived caller (the MCP server) keeps one per twin and its
//! frame stays current between calls (T34).

use crate::clock::{ms_since, now};
use crate::engine::{Down, TwinState, for_kind, free_unrecorded};
use crate::png_file;
use crate::screen::Session;
use crate::store::{Store, write_atomic};
use crate::twins_record::{ENDING, Recorded, with_ended};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_core::geometry::{Shot, ShotSpec};
use twin_core::keys;
use twin_core::name::TwinName;
use twin_core::pointer::{self, Button, PointerEvent};
use twin_core::record::{EngineKind, Os, Record};
use twin_core::render::render;
use twin_core::rfb_wire;
use twin_core::url::{AgentUrl, ScreenUrl};

/// How long a screenshot waits for a whole frame.
const FRAME: Duration = Duration::from_secs(10);

/// Which pixels coordinates are in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    /// The last full screenshot's pixels.
    Shot,
    /// Screen pixels.
    Screen,
}

impl Space {
    /// Its name in answers (T10).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Shot => "shot",
            Self::Screen => "screen",
        }
    }
}

/// A screenshot taken.
pub struct ShotOut {
    /// Where the PNG was written.
    pub path: PathBuf,
    /// The PNG.
    pub png: Vec<u8>,
    /// Its geometry.
    pub shot: Shot,
    /// How long it took.
    pub ms: u64,
}

/// The twins of one home.
pub struct Twins {
    pub(crate) store: Store,
    sessions: BTreeMap<String, Session>,
    /// An operation is under way whose session is not replaced when it ends (`in_one_session`).
    one_session: bool,
}

impl Twins {
    /// The twins of `home`.
    #[must_use]
    pub const fn new(home: PathBuf) -> Self {
        Self {
            store: Store::new(home),
            sessions: BTreeMap::new(),
            one_session: false,
        }
    }

    /// Records an attached twin.
    ///
    /// # Errors
    /// `invalid_name`, `usage` for a bad URL, `exists`.
    pub fn attach(
        &self,
        name: &str,
        screen: &str,
        agent: Option<&str>,
        os: Os,
    ) -> Result<Record, Failure> {
        let record = Record {
            name: TwinName::parse(name)?,
            engine: EngineKind::Attach,
            os,
            screen: ScreenUrl::parse(screen)?,
            agent: agent.map(AgentUrl::parse).transpose()?,
        };
        self.store.create(&record)?;
        Ok(record)
    }

    /// A twin's record.
    ///
    /// # Errors
    /// `invalid_name`, `not_found`, or `engine` for a broken record.
    pub fn record(&self, name: &str) -> Result<Record, Failure> {
        let name = TwinName::parse(name).map_err(|e| Failure::new(Code::NotFound, e.message))?;
        self.store.get(&name)
    }

    /// A twin's record and its state, probed.
    ///
    /// # Errors
    /// As `record`.
    pub fn show(&self, name: &str) -> Result<(Record, TwinState), Failure> {
        let r = self.record(name)?;
        let s = for_kind(r.engine).state(&r, &self.store.dir(&r.name), true);
        Ok((r, s))
    }

    /// Removes a twin, ending a running recording first (T49); one whose record is missing or
    /// cannot be read (a `create` or an `rm` was cut) goes by its folder.
    ///
    /// # Errors
    /// `not_found`, or `engine` when its machine does not stop or the disk refuses.
    pub fn remove(&mut self, name: &str) -> Result<Recorded, Failure> {
        let recorded = self.end_recording(name, ENDING);
        self.sessions.remove(name);
        match self.remove_idle(name) {
            Ok(()) => Ok(recorded),
            Err(e) => Err(with_ended(e, &recorded)),
        }
    }

    /// Removes a twin that nothing records.
    fn remove_idle(&self, name: &str) -> Result<(), Failure> {
        let key = match self.record(name) {
            Ok(r) => {
                let dir = self.store.dir(&r.name);
                if r.engine != EngineKind::Attach {
                    for_kind(r.engine).down(&r, &dir, Down::Kill)?;
                }
                r.name
            }
            Err(unread) => {
                let Ok(key) = TwinName::parse(name) else {
                    return Err(unread);
                };
                let dir = self.store.dir(&key);
                if !dir.is_dir() {
                    return Err(unread);
                }
                free_unrecorded(&dir).map_err(|e| {
                    Failure::new(e.code, format!("{}; {}", unread.message, e.message))
                })?;
                key
            }
        };
        self.store.remove(&key)
    }

    pub(crate) fn forget_session(&mut self, name: &str) {
        self.sessions.remove(name);
    }

    /// Runs `act` on twin `name` in one screen session from its first event to its last. A session
    /// that ended before is replaced; one that ends on the way, as a phone's does when it refuses an
    /// input, fails the operation instead of the rest going to a new one (T34).
    ///
    /// # Errors
    /// `act`'s, `unreachable` when the session ended.
    pub(crate) fn in_one_session<T>(
        &mut self,
        name: &str,
        act: impl FnOnce(&mut Self) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        if self.one_session {
            return act(self);
        }
        if self.sessions.get(name).is_some_and(|s| !s.alive()) {
            self.sessions.remove(name);
        }
        self.one_session = true;
        let done = act(self);
        self.one_session = false;
        done
    }

    /// The twin's session: the one held, or a new one when there is none or it has ended.
    pub(crate) fn session(&mut self, rec: &Record) -> Result<&Session, Failure> {
        let key = rec.name.as_str().to_owned();
        let held = self.sessions.get(&key).map(Session::standing);
        if self.one_session
            && let Some(Err(ended)) = held
        {
            return Err(ended);
        }
        if !matches!(held, Some(Ok(()))) {
            let fresh = Session::connect(&rec.screen)?;
            self.sessions.insert(key.clone(), fresh);
        }
        self.sessions
            .get(&key)
            .ok_or_else(|| Failure::new(Code::Engine, "the session vanished"))
    }

    /// One frame as PNG, written to `out` or into the twin's directory. Its region is read in
    /// `space` (T9); only a full shot becomes the space later clicks are read in.
    ///
    /// # Errors
    /// `not_found`, `unreachable`, `auth`, `usage` for a region outside the screen or a last shot
    /// of another screen size, `timeout`.
    pub fn screenshot(
        &mut self,
        name: &str,
        spec: &ShotSpec,
        space: Space,
        out: Option<PathBuf>,
    ) -> Result<ShotOut, Failure> {
        let start = now();
        let rec = self.record(name)?;
        let spec = match spec.region {
            Some(r) => ShotSpec {
                region: Some(self.space_map(&rec, space)?.0.region_to_screen(r)),
                ..*spec
            },
            None => *spec,
        };
        let session = self.session(&rec)?;
        let (shot, rgb) = session.with_frame(start + FRAME, |f| {
            Shot::plan(f.width(), f.height(), &spec).map(|shot| (shot, render(f, &shot)))
        })??;
        let png = png_file::encode(shot.width, shot.height, &rgb)?;
        let path = out.unwrap_or_else(|| self.store.dir(&rec.name).join("screenshot.png"));
        write_atomic(&path, &png)?;
        if spec.region.is_none() {
            self.store.save_shot(&rec.name, &shot)?;
        }
        Ok(ShotOut {
            path,
            png,
            shot,
            ms: ms_since(start),
        })
    }

    /// How coordinates in `space` map to the screen, and the space they are really read in:
    /// `screen` when no full shot was taken yet.
    pub(crate) fn space_map(
        &mut self,
        rec: &Record,
        space: Space,
    ) -> Result<(Shot, Space), Failure> {
        let (w, h) = self.session(rec)?.size();
        let last = match space {
            Space::Shot => self.store.last_shot(&rec.name),
            Space::Screen => None,
        };
        match last {
            Some(s) if s.fits(w, h) => Ok((s, Space::Shot)),
            Some(s) => Err(Failure::usage(format!(
                "the last screenshot was of a {}x{} screen and it is {w}x{h} now: take a new screenshot, or pass --space screen",
                s.screen_width, s.screen_height
            ))),
            None => Ok((Shot::identity(w, h), Space::Screen)),
        }
    }

    /// Screen pixels for coordinates in `space`.
    fn screen_point(
        &mut self,
        rec: &Record,
        space: Space,
        x: f64,
        y: f64,
    ) -> Result<(u16, u16), Failure> {
        Ok(self.space_map(rec, space)?.0.to_screen(x, y))
    }

    /// Sends pointer events at once and keeps where they left the pointer (T46).
    pub(crate) fn pointer(&mut self, rec: &Record, events: &[PointerEvent]) -> Result<(), Failure> {
        let bytes: Vec<u8> = events
            .iter()
            .flat_map(|e| rfb_wire::pointer_event(e.mask, e.x, e.y))
            .collect();
        self.session(rec)?.send(&bytes)?;
        if let Some(mut tape) = self.tape(rec) {
            events.iter().for_each(|e| tape.pointer(*e));
        }
        match events.last() {
            Some(e) => self.store.save_pointer(&rec.name, (e.x, e.y)),
            None => Ok(()),
        }
    }

    /// Clicks at a point; answers the screen pixel pressed and the space `at` was read in.
    ///
    /// # Errors
    /// `not_found`, `unreachable`, `auth`, `usage` for a last shot of another screen size.
    pub fn click(
        &mut self,
        name: &str,
        at: (f64, f64),
        button: Button,
        double: bool,
        space: Space,
    ) -> Result<((u16, u16), Space), Failure> {
        let rec = self.record(name)?;
        let (map, used) = self.space_map(&rec, space)?;
        let (x, y) = map.to_screen(at.0, at.1);
        self.pointer(&rec, &pointer::click(x, y, button, double))?;
        Ok(((x, y), used))
    }

    /// Scrolls at a point.
    ///
    /// # Errors
    /// As `click`.
    pub fn scroll(
        &mut self,
        name: &str,
        at: (f64, f64),
        dy: i32,
        dx: i32,
        space: Space,
    ) -> Result<(), Failure> {
        let rec = self.record(name)?;
        let (x, y) = self.screen_point(&rec, space, at.0, at.1)?;
        self.pointer(&rec, &pointer::scroll(x, y, dy, dx))
    }

    /// Drags from one point to another.
    ///
    /// # Errors
    /// As `click`.
    pub fn drag(
        &mut self,
        name: &str,
        from: (f64, f64),
        to: (f64, f64),
        space: Space,
    ) -> Result<(), Failure> {
        let rec = self.record(name)?;
        let a = self.screen_point(&rec, space, from.0, from.1)?;
        let b = self.screen_point(&rec, space, to.0, to.1)?;
        self.pointer(&rec, &pointer::drag(a, b))
    }

    /// Types text.
    ///
    /// # Errors
    /// `not_found`, `unreachable`, `auth`, `unsupported` for text the screen has no keys for.
    pub fn type_text(&mut self, name: &str, text: &str) -> Result<(), Failure> {
        let rec = self.record(name)?;
        self.in_one_session(name, |t| {
            t.session(&rec)?.keymap().can_type(text)?;
            t.session(&rec)?.input_taken()?;
            t.keys(&rec, &keys::type_text(text))?;
            t.session(&rec)?.input_taken()
        })
    }

    /// Presses a key or chord; an unknown key sends nothing.
    ///
    /// # Errors
    /// `usage` for an unknown key, then as `type_text`.
    pub fn key(&mut self, name: &str, combo: &str) -> Result<(), Failure> {
        let rec = self.record(name)?;
        keys::chord(combo, keys::Keymap::X11)?;
        let keymap = self.session(&rec)?.keymap();
        let events = keys::chord(combo, keymap)?;
        self.keys(&rec, &events)
    }

    pub(crate) fn keys(&mut self, rec: &Record, events: &[keys::KeyEvent]) -> Result<(), Failure> {
        self.session(rec)?.send_keys(events)?;
        if let Some(mut tape) = self.tape(rec) {
            let at = crate::clock::unix_ms();
            tape.put(&twin_core::camera_tape::typed(at, at));
        }
        Ok(())
    }

    /// Waits until the screen has been still for `idle`.
    ///
    /// # Errors
    /// `timeout` when it keeps changing, then as `click`.
    pub fn wait(&mut self, name: &str, idle: Duration, timeout: Duration) -> Result<(), Failure> {
        let deadline = now() + timeout;
        let rec = self.record(name)?;
        self.session(&rec)?.wait_idle(idle, deadline)
    }
}
