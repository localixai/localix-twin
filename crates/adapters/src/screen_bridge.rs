//! A screen served as VNC on loopback for an engine whose own screen is not VNC (docs/CONTRACT.md
//! T60, T61): the engine's runner hands it each new picture (`Screen::set`) and each client's
//! input goes to the engine's `Controls`. A client authenticates with the run's password, is sent
//! the latest picture once it asks, then only the tiles that changed (`screen_diff`).

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_core::pixels::WANTED;
use twin_core::rfb_server::{self, Incoming, Reader};
use twin_core::rfb_wire::{Parse, vnc_response};
use twin_core::screen_diff;

/// What one client's input does to the engine's device; one per client, as a pointer's buttons
/// are the client's own.
pub trait Controls: Send {
    /// A key pressed or released, by its keysym.
    ///
    /// # Errors
    /// When the engine does not take it.
    fn key(&mut self, down: bool, sym: u32) -> Result<(), Failure>;
    /// The pointer at `x`, `y` with buttons `mask`, on a `size` screen.
    ///
    /// # Errors
    /// When the engine does not take it.
    fn pointer(&mut self, mask: u8, x: u16, y: u16, size: (u16, u16)) -> Result<(), Failure>;
}

/// How long a new client waits for the first frame.
const FIRST_FRAME: Duration = Duration::from_secs(10);

/// The latest frame and what each client asked for.
#[derive(Default)]
struct Latest {
    seq: u64,
    width: u16,
    height: u16,
    pixels: Arc<Vec<u8>>,
    closed: bool,
    /// Per client: an update it asked for, and whether only changes.
    asked: BTreeMap<u64, bool>,
}

/// The screen shared by the frame reader and the clients.
#[derive(Default)]
pub struct Screen {
    latest: Mutex<Latest>,
    changed: Condvar,
}

fn side(v: u32) -> u16 {
    u16::try_from(v).unwrap_or(u16::MAX)
}

impl Screen {
    fn lock(&self) -> MutexGuard<'_, Latest> {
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
        drop(l);
        self.changed.notify_all();
    }

    /// The size of the latest picture.
    fn size(&self) -> (u16, u16) {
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

    /// The frames have stopped: every client is let go.
    pub fn close(&self) {
        self.lock().closed = true;
        self.changed.notify_all();
    }
}

/// What the clients share besides the screen.
pub struct Bridge {
    /// The screen.
    pub screen: Arc<Screen>,
    /// Makes a new client's input.
    pub controls: Box<dyn Fn() -> Box<dyn Controls> + Send + Sync>,
    /// The screen's password.
    pub password: String,
    /// The desktop name the server's init carries, which picks the client's keymap.
    pub name: &'static str,
}

/// Serves clients on `listener` until it fails.
pub fn serve(listener: &TcpListener, bridge: &Arc<Bridge>) {
    for (id, stream) in (1u64..).zip(listener.incoming().flatten()) {
        let b = Arc::clone(bridge);
        crate::emulator_boot::go("screen-client", move || {
            let _ = client(id, stream, &b);
            b.screen.lock().asked.remove(&id);
            b.screen.changed.notify_all();
        });
    }
}

fn io(e: &std::io::Error) -> Failure {
    Failure::new(Code::Engine, format!("screen client: {e}"))
}

fn client(id: u64, mut s: TcpStream, b: &Arc<Bridge>) -> Result<(), Failure> {
    let _ = s.set_nodelay(true);
    s.write_all(rfb_server::GREETING).map_err(|e| io(&e))?;
    let mut reader = Reader::new();
    let (mut buf, mut chunk) = (Vec::new(), vec![0u8; 64 << 10]);
    let mut challenge = [0u8; 16];
    let mut controls = (b.controls)();
    loop {
        match reader.next(&buf)? {
            Parse::Need(_) => {
                let n = s.read(&mut chunk).map_err(|e| io(&e))?;
                if n == 0 {
                    return Ok(());
                }
                buf.extend_from_slice(chunk.get(..n).unwrap_or_default());
            }
            Parse::Done(m, used) => {
                buf.drain(..used);
                match m {
                    Incoming::Version => s.write_all(&rfb_server::SECURITY).map_err(|e| io(&e))?,
                    Incoming::Security => {
                        challenge.copy_from_slice(&crate::vm_store::random(16)?);
                        s.write_all(&challenge).map_err(|e| io(&e))?;
                    }
                    Incoming::Response(r) => {
                        if r != vnc_response(&b.password, &challenge) {
                            let _ = s.write_all(&rfb_server::security_failed());
                            return Ok(());
                        }
                        s.write_all(&rfb_server::SECURITY_OK).map_err(|e| io(&e))?;
                    }
                    Incoming::Init => start_writer(id, &s, b)?,
                    Incoming::PixelFormat(pf) if pf != WANTED => {
                        return Err(Failure::new(
                            Code::Engine,
                            "this screen serves twin's own pixel format only",
                        ));
                    }
                    Incoming::Update { incremental } => {
                        b.screen.lock().asked.insert(id, incremental);
                        b.screen.changed.notify_all();
                    }
                    Incoming::Key { down, sym } => controls.key(down, sym)?,
                    Incoming::Pointer { mask, x, y } => {
                        controls.pointer(mask, x, y, b.screen.size())?;
                    }
                    Incoming::PixelFormat(_) | Incoming::Encodings(_) | Incoming::Cut => {}
                }
            }
        }
    }
}

/// Sends the init once there is a frame, then starts the client's writer.
fn start_writer(id: u64, s: &TcpStream, b: &Arc<Bridge>) -> Result<(), Failure> {
    let deadline = crate::clock::now() + FIRST_FRAME;
    let mut l = b.screen.lock();
    while l.seq == 0 && !l.closed {
        let left = deadline.saturating_duration_since(crate::clock::now());
        if left.is_zero() {
            return Err(Failure::new(Code::Timeout, "the device showed no picture"));
        }
        l = b
            .screen
            .changed
            .wait_timeout(l, left)
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .0;
    }
    let init = rfb_server::server_init(l.width, l.height, b.name);
    drop(l);
    let mut w = s.try_clone().map_err(|e| io(&e))?;
    w.write_all(&init).map_err(|e| io(&e))?;
    let screen = Arc::clone(&b.screen);
    crate::emulator_boot::go("screen-writer", move || writer(id, &mut w, &screen));
    Ok(())
}

/// What the client was last sent.
#[derive(Default)]
struct Sent {
    seq: u64,
    width: u16,
    height: u16,
    pixels: Arc<Vec<u8>>,
}

fn writer(id: u64, w: &mut TcpStream, screen: &Screen) {
    let mut sent = Sent::default();
    loop {
        let mut l = screen.lock();
        let ready = loop {
            if l.closed {
                return;
            }
            match l.asked.get(&id) {
                Some(&incremental) if !incremental || l.seq != sent.seq => break incremental,
                Some(_) | None => {}
            }
            l = screen
                .changed
                .wait(l)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        };
        let (seq, width, height, pixels) = (l.seq, l.width, l.height, Arc::clone(&l.pixels));
        drop(l);
        let mut msg = Vec::new();
        let rects = if (width, height) == (sent.width, sent.height) && ready {
            screen_diff::changed(
                &sent.pixels,
                &pixels,
                usize::from(width),
                usize::from(height),
            )
        } else {
            if (width, height) != (sent.width, sent.height) && sent.seq != 0 {
                msg.extend(rfb_server::resize(width, height));
            }
            vec![rfb_server::Rect {
                x: 0,
                y: 0,
                w: width,
                h: height,
            }]
        };
        sent = Sent {
            seq,
            width,
            height,
            pixels: Arc::clone(&pixels),
        };
        if rects.is_empty() {
            continue;
        }
        msg.extend(rfb_server::update(&pixels, width, &rects));
        screen.lock().asked.remove(&id);
        if w.write_all(&msg).is_err() {
            return;
        }
    }
}
