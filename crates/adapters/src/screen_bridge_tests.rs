//! Tests of a served screen's clients (T60, T61): each one's end is the end of all it held, and
//! the other side hears of it.

use super::{Bridge, Controls, Screen, serve};
use crate::clock::{now, sleep_until};
use crate::screen::Session;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_core::pixels::{PixelFormat, WANTED};
use twin_core::rfb_wire;
use twin_core::url::ScreenUrl;

const SOON: Duration = Duration::from_secs(5);

/// A device that takes no key.
struct Refusing;

impl Controls for Refusing {
    fn key(&mut self, _: bool, _: u32) -> Result<(), Failure> {
        Err(Failure::new(Code::Engine, "the device did not take it"))
    }

    fn pointer(&mut self, _: u8, _: u16, _: u16, _: (u16, u16)) -> Result<(), Failure> {
        Ok(())
    }
}

/// A served 8x8 screen and its URL.
fn served() -> (Arc<Screen>, ScreenUrl) {
    let screen = Arc::new(Screen::default());
    screen.set(8, 8, vec![7; 8 * 8 * 4]);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("vnc://:secret12@{}", listener.local_addr().unwrap());
    let bridge = Arc::new(Bridge {
        screen: Arc::clone(&screen),
        controls: Box::new(|| Box::new(Refusing)),
        password: "secret12".to_owned(),
        name: "a device",
    });
    crate::emulator_boot::go("test-screen", move || serve(&listener, &bridge));
    (screen, ScreenUrl::parse(&url).unwrap())
}

/// Waits, on the session's own news, until it has ended; how.
fn ended(session: &Session) -> Code {
    session.wait_for(now() + SOON, |_| false).unwrap_err().code
}

#[test]
fn a_client_that_left_leaves_nothing_behind() {
    let (screen, url) = served();
    for _ in 0..50 {
        let s = Session::connect(&url).unwrap();
        s.with_frame(now() + SOON, |f| f.width()).unwrap();
    }
    // The bridge and this test hold the screen; each writer still waiting would hold it too.
    let deadline = now() + SOON;
    while Arc::strong_count(&screen) > 2 && now() < deadline {
        sleep_until(now() + Duration::from_millis(10));
    }
    assert_eq!(Arc::strong_count(&screen), 2);
    assert!(screen.lock().clients.is_empty());
}

#[test]
fn an_input_the_device_refused_ends_the_session() {
    let (_screen, url) = served();
    let s = Session::connect(&url).unwrap();
    s.with_frame(now() + SOON, |f| f.width()).unwrap();
    s.send(&rfb_wire::key_event(true, 0x61)).unwrap();
    assert_eq!(ended(&s), Code::Unreachable);
    assert!(!s.alive(), "the next command opens a new session");
}

#[test]
fn a_screen_that_closed_lets_its_clients_go() {
    let (screen, url) = served();
    let s = Session::connect(&url).unwrap();
    s.with_frame(now() + SOON, |f| f.width()).unwrap();
    screen.close();
    assert_eq!(ended(&s), Code::Unreachable);
    assert!(Session::connect(&url).is_err(), "nor are new ones taken");
}

/// macOS's Screen Sharing (T67): it speaks 3.3, asks for pixels in an order of its own, and is
/// sent the picture so.
#[test]
fn a_client_of_3_3_is_shown_the_screen_in_its_own_pixel_format() {
    let (_screen, url) = served();
    let mut s = TcpStream::connect(url.as_str().rsplit('@').next().unwrap()).unwrap();
    s.set_read_timeout(Some(SOON)).unwrap();
    let read = |s: &mut TcpStream, n: usize| {
        let mut b = vec![0; n];
        s.read_exact(&mut b).unwrap();
        b
    };
    assert_eq!(read(&mut s, 12), b"RFB 003.008\n");
    s.write_all(b"RFB 003.003\n").unwrap();
    assert_eq!(read(&mut s, 4), [0, 0, 0, 2]);
    let challenge: [u8; 16] = read(&mut s, 16).try_into().unwrap();
    s.write_all(&rfb_wire::vnc_response("secret12", &challenge))
        .unwrap();
    assert_eq!(read(&mut s, 4), [0; 4]);
    s.write_all(&[1]).unwrap();
    let init = read(&mut s, 24);
    assert_eq!(init[..4], [0, 8, 0, 8]);
    read(&mut s, "a device".len());
    let big = PixelFormat {
        big_endian: true,
        ..WANTED
    };
    s.write_all(&rfb_wire::set_pixel_format(&big)).unwrap();
    s.write_all(&rfb_wire::update_request(false, 8, 8)).unwrap();
    let update = read(&mut s, 4 + 12 + 8 * 8 * 4);
    assert_eq!(update[..4], [0, 0, 0, 1]);
    assert!(update[16..].chunks(4).all(|px| px == [0, 7, 7, 7]));
}
