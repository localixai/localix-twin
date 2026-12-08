//! The screen an `emulator` twin serves (docs/CONTRACT.md T60): a screen-protocol server on a
//! local port, behind the password in the twin's screen URL, so every screen command works on an
//! Android twin as on any other. Frames come from the emulator's frame stream into one shared
//! latest frame; each client keeps a copy of what it was sent and gets only the tiles that
//! changed, when it asks and once there is a change (a still screen sends nothing). Its pointer
//! and keys go to the emulator's input stream. Waiting follows events: a writer sleeps on a
//! condition variable woken by a new frame or by its client's request (LS-EVT-1).

use crate::grpc_curl::Input;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_core::emulator_wire::{Image, Pointer, key_event};
use twin_core::pixels::WANTED;
use twin_core::rfb_server::{self, Incoming, Reader};
use twin_core::rfb_wire::{Parse, vnc_response};
use twin_core::screen_diff;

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

    /// Takes a frame from the emulator.
    pub fn feed(&self, image: &Image<'_>) {
        let pixels = Arc::new(screen_diff::to_wanted(image.rgb));
        let mut l = self.lock();
        l.seq += 1;
        l.width = side(image.width);
        l.height = side(image.height);
        l.pixels = pixels;
        drop(l);
        self.changed.notify_all();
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
    /// The emulator's input stream.
    pub input: Arc<Mutex<Input>>,
    /// The screen's password.
    pub password: String,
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
    let mut pointer = Pointer::default();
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
                    Incoming::Key { down, sym } => {
                        if let Some(event) = key_event(down, sym) {
                            send(b, &event)?;
                        }
                    }
                    Incoming::Pointer { mask, x, y } => {
                        for event in pointer.event(mask, x, y) {
                            send(b, &event)?;
                        }
                    }
                    Incoming::PixelFormat(_) | Incoming::Encodings(_) | Incoming::Cut => {}
                }
            }
        }
    }
}

fn send(b: &Bridge, event: &[u8]) -> Result<(), Failure> {
    b.input
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .send(event)
}

/// Sends the init once there is a frame, then starts the client's writer.
fn start_writer(id: u64, s: &TcpStream, b: &Arc<Bridge>) -> Result<(), Failure> {
    let deadline = crate::clock::now() + FIRST_FRAME;
    let mut l = b.screen.lock();
    while l.seq == 0 && !l.closed {
        let left = deadline.saturating_duration_since(crate::clock::now());
        if left.is_zero() {
            return Err(Failure::new(Code::Timeout, "the emulator sent no frame"));
        }
        l = b
            .screen
            .changed
            .wait_timeout(l, left)
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .0;
    }
    let init = rfb_server::server_init(l.width, l.height, "twin android");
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
