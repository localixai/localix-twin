//! The operations of the contract over a store, its engines and screen sessions
//! (docs/CONTRACT.md §3): what the command line and the MCP server both call. Sessions are kept
//! while this value lives, so a long-lived caller (the MCP server) keeps one per twin and its
//! frame stays current between calls (T34).

use crate::clock::{ms_since, now};
use crate::engine::{TwinState, for_kind};
use crate::png_file;
use crate::screen::Session;
use crate::store::{Store, write_atomic};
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
    /// The last screenshot's pixels.
    Shot,
    /// Screen pixels.
    Screen,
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
}

impl Twins {
    /// The twins of `home`.
    #[must_use]
    pub const fn new(home: PathBuf) -> Self {
        Self {
            store: Store::new(home),
            sessions: BTreeMap::new(),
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

    /// Every twin with its state (not probed: listing stays fast).
    ///
    /// # Errors
    /// `engine` for a record that cannot be read.
    pub fn list(&self) -> Result<Vec<(Record, TwinState)>, Failure> {
        Ok(self
            .store
            .list()?
            .into_iter()
            .map(|r| {
                let s = for_kind(r.engine).state(&r, false);
                (r, s)
            })
            .collect())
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
        let s = for_kind(r.engine).state(&r, true);
        Ok((r, s))
    }

    /// Removes a twin.
    ///
    /// # Errors
    /// `not_found`, or `engine` when the disk refuses.
    pub fn remove(&mut self, name: &str) -> Result<(), Failure> {
        let r = self.record(name)?;
        self.sessions.remove(name);
        self.store.remove(&r.name)
    }

    /// Starts a twin through its engine.
    ///
    /// # Errors
    /// `not_found`, or the engine's failure.
    pub fn up(&self, name: &str) -> Result<(), Failure> {
        let r = self.record(name)?;
        for_kind(r.engine).up(&r)
    }

    /// Stops a twin through its engine.
    ///
    /// # Errors
    /// `not_found`, or the engine's failure.
    pub fn down(&self, name: &str) -> Result<(), Failure> {
        let r = self.record(name)?;
        for_kind(r.engine).down(&r)
    }

    fn session(&mut self, rec: &Record) -> Result<&Session, Failure> {
        let key = rec.name.as_str().to_owned();
        if self.sessions.get(&key).is_none_or(|s| !s.alive()) {
            let fresh = Session::connect(&rec.screen)?;
            self.sessions.insert(key.clone(), fresh);
        }
        self.sessions
            .get(&key)
            .ok_or_else(|| Failure::new(Code::Engine, "the session vanished"))
    }

    /// One frame as PNG, written to `out` or into the twin's directory.
    ///
    /// # Errors
    /// `not_found`, `unreachable`, `auth`, `usage` for a region outside the screen, `timeout`.
    pub fn screenshot(
        &mut self,
        name: &str,
        spec: &ShotSpec,
        out: Option<PathBuf>,
    ) -> Result<ShotOut, Failure> {
        let start = now();
        let rec = self.record(name)?;
        let session = self.session(&rec)?;
        let (shot, rgb) = session.with_frame(start + FRAME, |f| {
            Shot::plan(f.width(), f.height(), spec).map(|shot| (shot, render(f, &shot)))
        })??;
        let png = png_file::encode(shot.width, shot.height, &rgb)?;
        let path = out.unwrap_or_else(|| self.store.dir(&rec.name).join("screenshot.png"));
        write_atomic(&path, &png)?;
        self.store.save_shot(&rec.name, &shot)?;
        Ok(ShotOut {
            path,
            png,
            shot,
            ms: ms_since(start),
        })
    }

    /// Screen pixels for coordinates in `space`.
    fn screen_point(
        &mut self,
        rec: &Record,
        space: Space,
        x: f64,
        y: f64,
    ) -> Result<(u16, u16), Failure> {
        let (w, h) = self.session(rec)?.size();
        let map = match space {
            Space::Shot => self
                .store
                .last_shot(&rec.name)
                .unwrap_or_else(|| Shot::identity(w, h)),
            Space::Screen => Shot::identity(w, h),
        };
        Ok(map.to_screen(x, y))
    }

    fn pointer(&mut self, rec: &Record, events: &[PointerEvent]) -> Result<(), Failure> {
        let bytes: Vec<u8> = events
            .iter()
            .flat_map(|e| rfb_wire::pointer_event(e.mask, e.x, e.y))
            .collect();
        self.session(rec)?.send(&bytes)
    }

    /// Clicks at a point.
    ///
    /// # Errors
    /// `not_found`, `unreachable`, `auth`.
    pub fn click(
        &mut self,
        name: &str,
        at: (f64, f64),
        button: Button,
        double: bool,
        space: Space,
    ) -> Result<(u16, u16), Failure> {
        let rec = self.record(name)?;
        let (x, y) = self.screen_point(&rec, space, at.0, at.1)?;
        self.pointer(&rec, &pointer::click(x, y, button, double))?;
        Ok((x, y))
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
    /// `not_found`, `unreachable`, `auth`.
    pub fn type_text(&mut self, name: &str, text: &str) -> Result<(), Failure> {
        let rec = self.record(name)?;
        self.keys(&rec, &keys::type_text(text))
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

    fn keys(&mut self, rec: &Record, events: &[keys::KeyEvent]) -> Result<(), Failure> {
        let bytes: Vec<u8> = events
            .iter()
            .flat_map(|e| rfb_wire::key_event(e.down, e.sym))
            .collect();
        self.session(rec)?.send(&bytes)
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
