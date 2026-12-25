//! The newest picture of a screen twin serves itself (docs/CONTRACT.md T60, T61), shared by whoever
//! reads it from the device and the clients `screen_bridge` serves: each waits here for the other.

use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use twin_core::screen_diff;

/// The latest frame and what each client asked for.
#[derive(Default)]
pub(crate) struct Latest {
    pub(crate) seq: u64,
    pub(crate) width: u16,
    pub(crate) height: u16,
    pub(crate) pixels: Arc<Vec<u8>>,
    pub(crate) closed: bool,
    /// Pictures are taken only while a client is here to see them.
    pub(crate) on_demand: bool,
    /// When the last client left, or pictures began to be taken on demand.
    pub(crate) left: Option<Instant>,
    /// The device has shown something newer than the picture here, which nobody was here to see.
    pub(crate) behind: bool,
    /// The clients here now; per client, an update it asked for, and whether only changes.
    pub(crate) clients: BTreeMap<u64, Option<bool>>,
}

/// The screen shared by the frame reader and the clients.
#[derive(Default)]
pub struct Screen {
    latest: Mutex<Latest>,
    pub(crate) changed: Condvar,
}

fn side(v: u32) -> u16 {
    u16::try_from(v).unwrap_or(u16::MAX)
}

impl Screen {
    pub(crate) fn lock(&self) -> MutexGuard<'_, Latest> {
        self.latest
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Takes a new `width` by `height` picture in the wanted pixel format.
    pub fn set(&self, width: u32, height: u32, pixels: Vec<u8>) {
        let pixels = Arc::new(pixels);
        let mut l = self.lock();
        l.seq += 1;
        l.width = side(width);
        l.height = side(height);
        l.pixels = pixels;
        l.behind = false;
        drop(l);
        self.changed.notify_all();
    }

    /// From now on a picture is taken only for a client: [`Screen::wait_wanted`] waits for one.
    pub fn on_demand(&self) {
        let mut l = self.lock();
        l.on_demand = true;
        l.left = Some(crate::clock::now());
    }

    /// A client has left.
    pub(crate) fn gone(&self, id: u64) {
        let mut l = self.lock();
        l.clients.remove(&id);
        l.left = Some(crate::clock::now());
        drop(l);
        self.changed.notify_all();
    }

    /// Whether nobody has been here for `since`, so the device may be let be until somebody is.
    pub fn deserted(&self, since: Duration) -> bool {
        let l = self.lock();
        l.on_demand && l.clients.is_empty() && l.left.is_some_and(|t| t.elapsed() >= since)
    }

    /// The device shows something new: returns once somebody is here to see it. A client that
    /// comes waits for it, and is never shown the picture before.
    pub fn wait_wanted(&self) {
        let mut l = self.lock();
        while l.on_demand && l.clients.is_empty() && !l.closed {
            l.behind = true;
            l = self
                .changed
                .wait(l)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }

    /// The size of the latest picture.
    pub(crate) fn size(&self) -> (u16, u16) {
        let l = self.lock();
        (l.width, l.height)
    }

    /// Waits until the latest picture is drawn, its edges not all dark (`screen_diff::dark_edges`:
    /// a phone's boot screen, black or blank but for a mark in the middle), at most `limit`;
    /// whether it is. Wakes on each new picture.
    pub fn wait_drawn(&self, limit: Duration) -> bool {
        let deadline = crate::clock::now() + limit;
        let mut l = self.lock();
        loop {
            let (w, h) = (usize::from(l.width), usize::from(l.height));
            if l.seq > 0 && !screen_diff::dark_edges(&l.pixels, w, h) {
                return true;
            }
            let left = deadline.saturating_duration_since(crate::clock::now());
            if l.closed || left.is_zero() {
                return false;
            }
            l = self
                .changed
                .wait_timeout(l, left)
                .map_or_else(|e| e.into_inner().0, |(g, _)| g);
        }
    }

    /// Waits until no new picture has come for `quiet` (a home screen whose icons are still being
    /// drawn changes every few hundred milliseconds), at most `limit`; whether it settled.
    pub fn wait_still(&self, quiet: Duration, limit: Duration) -> bool {
        let deadline = crate::clock::now() + limit;
        let mut l = self.lock();
        loop {
            let seq = l.seq;
            let left = deadline.saturating_duration_since(crate::clock::now());
            if l.closed || left.is_zero() {
                return false;
            }
            let (g, waited) = self
                .changed
                .wait_timeout_while(l, quiet.min(left), |x| x.seq == seq && !x.closed)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            l = g;
            if waited.timed_out() && l.seq == seq {
                return quiet <= left;
            }
        }
    }

    /// Notes what client `id` asked for, or that it was answered.
    pub(crate) fn ask(&self, id: u64, update: Option<bool>) {
        if let Some(asked) = self.lock().clients.get_mut(&id) {
            *asked = update;
        }
    }

    /// The frames have stopped: every client is let go.
    pub fn close(&self) {
        self.lock().closed = true;
        self.changed.notify_all();
    }
}
