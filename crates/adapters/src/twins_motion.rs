//! Driving a twin's screen the way a person would, for an agent and for a film (docs/CONTRACT.md
//! T46, T47): the pointer glides from where `twin` last put it, and text goes at a typing pace.
//! The core says where and when; this sends each event at its moment.

use crate::clock::{ms_since, now, sleep_until, unix_ms};
use crate::twins::{Space, Twins};
use std::time::Duration;
use twin_core::code::Failure;
use twin_core::motion::{self, Timed};
use twin_core::pointer::{Button, PointerEvent};
use twin_core::record::Record;
use twin_core::rfb_wire;
use twin_core::{cadence, camera_tape};

/// The left button's bit in a pointer mask.
const LEFT: u8 = 1;

impl Twins {
    /// Where a glide on this twin starts: where `twin` last put the pointer, else the centre.
    fn pointer_now(&mut self, rec: &Record) -> Result<(u16, u16), Failure> {
        if let Some(p) = self.store.last_pointer(&rec.name) {
            return Ok(p);
        }
        let (w, h) = self.session(rec)?.size();
        Ok((
            u16::try_from(w / 2).unwrap_or(0),
            u16::try_from(h / 2).unwrap_or(0),
        ))
    }

    /// Sends timed pointer events, each at its moment from now, and keeps where they ended.
    fn glide_events(
        &mut self,
        rec: &Record,
        events: &[Timed<PointerEvent>],
    ) -> Result<(), Failure> {
        let start = now();
        let mut tape = self.tape(rec);
        for t in events {
            sleep_until(start + Duration::from_millis(u64::from(t.at_ms)));
            let e = t.event;
            self.session(rec)?
                .send(&rfb_wire::pointer_event(e.mask, e.x, e.y))?;
            if let Some(tape) = &mut tape {
                tape.pointer(e);
            }
        }
        match events.last() {
            Some(t) => self.store.save_pointer(&rec.name, (t.event.x, t.event.y)),
            None => Ok(()),
        }
    }

    /// Glides the pointer to `to` (screen pixels) over `ms` with `mask` held.
    fn glide_to(&mut self, rec: &Record, to: (u16, u16), ms: u32, mask: u8) -> Result<(), Failure> {
        let from = self.pointer_now(rec)?;
        self.glide_events(rec, &motion::glide(from, to, ms, mask))
    }

    /// Moves the pointer to a point, gliding over `glide` ms when given; answers the screen pixel
    /// reached and the time it took.
    ///
    /// # Errors
    /// `not_found`, `unreachable`, `auth`, `usage` for a last shot of another screen size.
    pub fn move_to(
        &mut self,
        name: &str,
        at: (f64, f64),
        glide: Option<u32>,
        space: Space,
    ) -> Result<((u16, u16), u64), Failure> {
        let start = now();
        let rec = self.record(name)?;
        let to = self.space_map(&rec, space)?.0.to_screen(at.0, at.1);
        match glide {
            Some(ms) => self.in_one_session(name, |t| t.glide_to(&rec, to, ms, 0))?,
            None => self.pointer(
                &rec,
                &[PointerEvent {
                    mask: 0,
                    x: to.0,
                    y: to.1,
                }],
            )?,
        }
        Ok((to, ms_since(start)))
    }

    /// A click that first glides to its point over `glide` ms.
    ///
    /// # Errors
    /// As `move_to`.
    pub fn click_gliding(
        &mut self,
        name: &str,
        at: (f64, f64),
        button: Button,
        double: bool,
        space: Space,
        glide: u32,
    ) -> Result<((u16, u16), u64), Failure> {
        self.in_one_session(name, |t| {
            let (to, ms) = t.move_to(name, at, Some(glide), space)?;
            t.click(name, at, button, double, space)?;
            Ok((to, ms))
        })
    }

    /// A drag that glides to its start with no button, then carries the left button to its end
    /// over the same `glide` ms.
    ///
    /// # Errors
    /// As `move_to`.
    pub fn drag_gliding(
        &mut self,
        name: &str,
        from: (f64, f64),
        to: (f64, f64),
        space: Space,
        glide: u32,
    ) -> Result<u64, Failure> {
        let start = now();
        let rec = self.record(name)?;
        let map = self.space_map(&rec, space)?.0;
        let (a, b) = (map.to_screen(from.0, from.1), map.to_screen(to.0, to.1));
        let event = |mask, (x, y)| [PointerEvent { mask, x, y }];
        self.in_one_session(name, |t| {
            t.glide_to(&rec, a, glide, 0)?;
            t.pointer(&rec, &event(LEFT, a))?;
            t.glide_events(&rec, &motion::glide(a, b, glide, LEFT))?;
            t.pointer(&rec, &event(0, b))
        })?;
        Ok(ms_since(start))
    }

    /// Types text at about `cps` characters a second; answers the time it took.
    ///
    /// # Errors
    /// `usage` for a rate out of range, then as `type_text`.
    pub fn type_paced(&mut self, name: &str, text: &str, cps: u32) -> Result<u64, Failure> {
        let events = cadence::paced(text, cps)?;
        let rec = self.record(name)?;
        self.in_one_session(name, |twins| {
            twins.session(&rec)?.keymap().can_type(text)?;
            twins.session(&rec)?.input_taken()?;
            let start = now();
            let (mut tape, began) = (twins.tape(&rec), unix_ms());
            for t in &events {
                sleep_until(start + Duration::from_millis(u64::from(t.at_ms)));
                twins
                    .session(&rec)?
                    .send(&rfb_wire::key_event(t.event.down, t.event.sym))?;
            }
            if let Some(tape) = &mut tape {
                tape.put(&camera_tape::typed(began, unix_ms()));
            }
            let ms = ms_since(start);
            twins.session(&rec)?.input_taken()?;
            Ok(ms)
        })
    }
}

#[cfg(test)]
#[path = "twins_motion_tests.rs"]
mod tests;
