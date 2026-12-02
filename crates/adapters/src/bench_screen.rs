//! A local screen for `twin bench` (docs/CONTRACT.md T37): an RFB 3.8 server on 127.0.0.1 with no
//! password, serving one fixed frame for every full request and reporting each pointer event it
//! receives, so a click's round trip can be timed.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};
use twin_core::code::{Code, Failure};
use twin_core::pixels::WANTED;

/// A running bench screen.
pub struct BenchScreen {
    /// Its URL.
    pub url: String,
    /// Pointer masks, as they arrive.
    pub pointer: Receiver<u8>,
}

/// One full-frame update of a `w` x `h` gradient, as the server sends it.
#[must_use]
pub fn frame_update(w: u16, h: u16) -> Vec<u8> {
    let mut m = vec![0, 0, 0, 1];
    for v in [0u16, 0, w, h] {
        m.extend_from_slice(&v.to_be_bytes());
    }
    m.extend_from_slice(&0i32.to_be_bytes());
    m.reserve(usize::from(w) * usize::from(h) * 4);
    for y in 0..h {
        for x in 0..w {
            let [xl, _] = x.to_le_bytes();
            let [yl, _] = y.to_le_bytes();
            m.extend_from_slice(&[xl, yl, xl ^ yl, 0]);
        }
    }
    m
}

/// Starts the screen.
///
/// # Errors
/// `engine` when it cannot listen.
pub fn start(w: u16, h: u16) -> Result<BenchScreen, Failure> {
    let l = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| Failure::new(Code::Engine, format!("bench screen: {e}")))?;
    let url = format!(
        "vnc://{}",
        l.local_addr()
            .map_err(|e| Failure::new(Code::Engine, e.to_string()))?
    );
    let (tx, rx) = channel();
    let update = frame_update(w, h);
    std::thread::Builder::new()
        .name("twin-bench-screen".into())
        .spawn(move || {
            for s in l.incoming().flatten() {
                let _ = serve(s, w, h, &update, &tx);
            }
        })
        .map_err(|e| Failure::new(Code::Engine, e.to_string()))?;
    Ok(BenchScreen { url, pointer: rx })
}

fn take<const N: usize>(s: &mut TcpStream) -> std::io::Result<[u8; N]> {
    let mut b = [0u8; N];
    s.read_exact(&mut b)?;
    Ok(b)
}

fn serve(mut s: TcpStream, w: u16, h: u16, update: &[u8], tx: &Sender<u8>) -> std::io::Result<()> {
    s.set_nodelay(true)?;
    s.write_all(b"RFB 003.008\n")?;
    take::<12>(&mut s)?;
    s.write_all(&[1, 1])?;
    take::<1>(&mut s)?;
    s.write_all(&[0, 0, 0, 0])?;
    take::<1>(&mut s)?;
    let mut init = Vec::new();
    init.extend_from_slice(&w.to_be_bytes());
    init.extend_from_slice(&h.to_be_bytes());
    init.extend_from_slice(&WANTED.to_bytes());
    init.extend_from_slice(&5u32.to_be_bytes());
    init.extend_from_slice(b"bench");
    s.write_all(&init)?;
    loop {
        let [kind] = take::<1>(&mut s)?;
        match kind {
            0 => drop(take::<19>(&mut s)?),
            2 => {
                let [_, a, b] = take::<3>(&mut s)?;
                let mut skip = vec![0u8; usize::from(u16::from_be_bytes([a, b])) * 4];
                s.read_exact(&mut skip)?;
            }
            3 => {
                let [incremental, ..] = take::<9>(&mut s)?;
                if incremental == 0 {
                    s.write_all(update)?;
                }
            }
            4 => drop(take::<7>(&mut s)?),
            5 => {
                let [mask, ..] = take::<5>(&mut s)?;
                let _ = tx.send(mask);
            }
            _ => return Ok(()),
        }
    }
}
