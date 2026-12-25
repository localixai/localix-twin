//! A screen served as VNC on loopback for an engine whose own screen is not VNC (docs/CONTRACT.md
//! T60, T61): the engine's runner hands it each new picture (`Screen::set`) and each client's
//! input goes to the engine's `Controls`. A client authenticates with the run's password, is sent
//! the latest picture once it asks, then only the tiles that changed (`screen_diff`), in the pixel
//! format it asked for. twin's own commands are clients, and so is macOS's Screen Sharing (T67).

pub use crate::screen_latest::Screen;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_core::pixels::{PixelFormat, WANTED};
use twin_core::rfb_server::{self, Incoming, Reader, Version};
use twin_core::rfb_update;
use twin_core::rfb_wire::{ENC_DESKTOP_SIZE, Parse, vnc_response};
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
/// How long a refused connection waits for a client to leave, which frees what it lacked.
const REFUSED: Duration = Duration::from_secs(1);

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

/// Serves clients on `listener` for as long as the process lives. A connection the system refuses
/// (no descriptor left) is written to the run's log and the next is taken once a client has left,
/// never at once: the same failure would come back at full speed.
pub fn serve(listener: &TcpListener, bridge: &Arc<Bridge>) {
    for (id, stream) in (1u64..).zip(listener.incoming()) {
        match stream {
            Ok(stream) => {
                let b = Arc::clone(bridge);
                crate::emulator_boot::go("screen-client", move || attend(id, stream, &b));
            }
            Err(e) => {
                let _ = writeln!(std::io::stderr(), "screen: a client was refused: {e}");
                let l = bridge.screen.lock();
                let here = l.clients.len();
                drop(
                    bridge
                        .screen
                        .changed
                        .wait_timeout_while(l, REFUSED, |l| l.clients.len() >= here),
                );
            }
        }
    }
}

/// Serves one client to its end, however it ends: its writer returns and its connection closes,
/// so the other side hears it is gone and never types into a session nobody reads.
fn attend(id: u64, stream: TcpStream, b: &Arc<Bridge>) {
    b.screen.lock().clients.insert(id, None);
    b.screen.changed.notify_all();
    if let Ok(s) = stream.try_clone() {
        if let Err(e) = client(id, stream, b) {
            let _ = writeln!(std::io::stderr(), "screen: {}", e.message);
        }
        let _ = s.shutdown(Shutdown::Both);
    }
    b.screen.gone(id);
}

fn io(e: &std::io::Error) -> Failure {
    Failure::new(Code::Engine, format!("screen client: {e}"))
}

/// How a client reads pictures, as it said last.
#[derive(Clone, Copy)]
struct Reads {
    format: PixelFormat,
    /// It takes a new size of the screen.
    resizes: bool,
}

/// The same, shared by the client's reader and its writer.
struct Told(Mutex<Reads>);

impl Told {
    /// Before a client said anything: the format the init names.
    fn new() -> Arc<Self> {
        Arc::new(Self(Mutex::new(Reads {
            format: WANTED,
            resizes: false,
        })))
    }

    fn lock(&self) -> MutexGuard<'_, Reads> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

fn client(id: u64, mut s: TcpStream, b: &Arc<Bridge>) -> Result<(), Failure> {
    let _ = s.set_nodelay(true);
    s.write_all(rfb_server::GREETING).map_err(|e| io(&e))?;
    let mut reader = Reader::new();
    let (mut buf, mut chunk) = (Vec::new(), vec![0u8; 64 << 10]);
    let mut challenge = [0u8; 16];
    let mut version = Version::default();
    let told = Told::new();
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
                    Incoming::Version(v) => {
                        version = v;
                        s.write_all(v.security()).map_err(|e| io(&e))?;
                        // A client of 3.3 picks nothing: its challenge comes at once.
                        if v == Version::V33 {
                            challenge = challenged(&mut s)?;
                        }
                    }
                    Incoming::Security => challenge = challenged(&mut s)?,
                    Incoming::Response(r) => {
                        if r != vnc_response(&b.password, &challenge) {
                            let _ = s.write_all(&version.refused());
                            return Ok(());
                        }
                        s.write_all(&rfb_server::SECURITY_OK).map_err(|e| io(&e))?;
                    }
                    Incoming::Init => start_writer(id, &s, b, &told)?,
                    Incoming::PixelFormat(pf) if !pf.writable() => {
                        return Err(Failure::new(
                            Code::Engine,
                            "this screen serves true colour of 8, 16 or 32 bits a pixel",
                        ));
                    }
                    Incoming::PixelFormat(pf) => told.lock().format = pf,
                    Incoming::Encodings(list) => {
                        told.lock().resizes = list.contains(&ENC_DESKTOP_SIZE);
                    }
                    Incoming::Update { incremental } => {
                        b.screen.ask(id, Some(incremental));
                        b.screen.changed.notify_all();
                    }
                    Incoming::Key { down, sym } => controls.key(down, sym)?,
                    Incoming::Pointer { mask, x, y } => {
                        controls.pointer(mask, x, y, b.screen.size())?;
                    }
                    Incoming::Cut => {}
                }
            }
        }
    }
}

/// Sends a new challenge; it, to hold the answer against.
fn challenged(s: &mut TcpStream) -> Result<[u8; 16], Failure> {
    let mut challenge = [0u8; 16];
    challenge.copy_from_slice(&crate::vm_store::random(16)?);
    s.write_all(&challenge).map_err(|e| io(&e))?;
    Ok(challenge)
}

/// Sends the init once there is a frame, then starts the client's writer.
fn start_writer(id: u64, s: &TcpStream, b: &Arc<Bridge>, told: &Arc<Told>) -> Result<(), Failure> {
    let deadline = crate::clock::now() + FIRST_FRAME;
    let mut l = b.screen.lock();
    while (l.seq == 0 || l.behind) && !l.closed {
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
    if l.closed {
        return Err(Failure::new(Code::Engine, "the device's screen has ended"));
    }
    let init = rfb_update::server_init(l.width, l.height, b.name);
    drop(l);
    let mut w = s.try_clone().map_err(|e| io(&e))?;
    w.write_all(&init).map_err(|e| io(&e))?;
    let (screen, told) = (Arc::clone(&b.screen), Arc::clone(told));
    crate::emulator_boot::go("screen-writer", move || {
        writer(id, &mut w, &screen, &told);
        // The client's reader hears it too, and the session ends as a whole.
        let _ = w.shutdown(Shutdown::Both);
    });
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

fn writer(id: u64, w: &mut TcpStream, screen: &Screen, told: &Told) {
    let mut sent = Sent::default();
    loop {
        let mut l = screen.lock();
        let ready = loop {
            if l.closed {
                return;
            }
            match l.clients.get(&id) {
                Some(&Some(incremental)) if !incremental || l.seq != sent.seq => break incremental,
                Some(_) => {}
                None => return,
            }
            l = screen
                .changed
                .wait(l)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        };
        let (seq, width, height, pixels) = (l.seq, l.width, l.height, Arc::clone(&l.pixels));
        drop(l);
        let reads = *told.lock();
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
                if !reads.resizes {
                    // It cannot be told: it comes back to a screen of the new size.
                    return;
                }
                msg.extend(rfb_update::resize(width, height));
            }
            vec![rfb_update::Rect {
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
        msg.extend(rfb_update::update(&pixels, width, &rects, &reads.format));
        screen.ask(id, None);
        if w.write_all(&msg).is_err() {
            return;
        }
    }
}

#[cfg(test)]
#[path = "screen_bridge_tests.rs"]
mod tests;
