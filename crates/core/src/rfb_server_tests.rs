//! Tests of the server's side: what twin's own client sends reads back, split anywhere, and what
//! the server writes reads in twin's own client.

use super::{Incoming, Reader, Rect, resize, server_init, update};
use crate::pixels::WANTED;
use crate::rfb_reader::{self, Event};
use crate::rfb_wire::{self, ENCODINGS, Parse};

fn client_bytes() -> Vec<u8> {
    let mut b = b"RFB 003.008\n".to_vec();
    b.push(2);
    b.extend([9u8; 16]);
    b.push(1);
    b.extend(rfb_wire::set_pixel_format(&WANTED));
    b.extend(rfb_wire::set_encodings(&ENCODINGS));
    b.extend(rfb_wire::update_request(false, 10, 10));
    b.extend(rfb_wire::key_event(true, 0xff0d));
    b.extend(rfb_wire::pointer_event(1, 300, 400));
    b.extend([6, 0, 0, 0, 0, 0, 0, 2, b'h', b'i']);
    b.extend(rfb_wire::update_request(true, 10, 10));
    b
}

fn read_all(b: &[u8], step: usize) -> Vec<Incoming> {
    let mut r = Reader::new();
    let (mut have, mut fed, mut out) = (Vec::new(), 0, Vec::new());
    loop {
        match r.next(&have).unwrap() {
            Parse::Done(m, n) => {
                out.push(m);
                have.drain(..n);
            }
            Parse::Need(_) if fed >= b.len() => return out,
            Parse::Need(_) => {
                let end = (fed + step).min(b.len());
                have.extend_from_slice(&b[fed..end]);
                fed = end;
            }
        }
    }
}

#[test]
fn twins_client_reads_whole_and_split_anywhere() {
    let b = client_bytes();
    let whole = read_all(&b, b.len());
    assert_eq!(
        whole,
        [
            Incoming::Version,
            Incoming::Security,
            Incoming::Response([9; 16]),
            Incoming::Init,
            Incoming::PixelFormat(WANTED),
            Incoming::Encodings(ENCODINGS.to_vec()),
            Incoming::Update { incremental: false },
            Incoming::Key {
                down: true,
                sym: 0xff0d
            },
            Incoming::Pointer {
                mask: 1,
                x: 300,
                y: 400
            },
            Incoming::Cut,
            Incoming::Update { incremental: true },
        ]
    );
    for step in [1, 2, 3, 7, 13] {
        assert_eq!(read_all(&b, step), whole, "split every {step} bytes");
    }
}

#[test]
fn an_old_client_or_another_security_type_is_refused() {
    assert!(Reader::new().next(b"RFB 003.003\n").is_err());
    let mut r = Reader::new();
    r.next(b"RFB 003.008\n").unwrap();
    assert!(r.next(&[1]).is_err(), "no authentication is not offered");
}

#[test]
fn the_init_reads_in_twins_client() {
    let b = server_init(1080, 2400, "twin android");
    let Parse::Done(init, n) = rfb_wire::server_init(&b) else {
        panic!()
    };
    assert_eq!((init.width, init.height, n), (1080, 2400, b.len()));
    assert_eq!((init.format, init.name.as_str()), (WANTED, "twin android"));
}

#[test]
fn an_update_reads_in_twins_client() {
    let px: Vec<u8> = (0..48u8).collect();
    let r = Rect {
        x: 1,
        y: 1,
        w: 2,
        h: 2,
    };
    let b = update(&px, 4, &[r]);
    let mut c = rfb_reader::Reader::default();
    let Parse::Done(Event::UpdateStart, n) = c.next(&b, 4).unwrap() else {
        panic!()
    };
    let Parse::Done(Event::Raw { x, y, w, h, data }, _) = c.next(&b[n..], 4).unwrap() else {
        panic!()
    };
    assert_eq!((x, y, w, h), (1, 1, 2, 2));
    assert_eq!(data, [&px[20..28], &px[36..44]].concat());
    let s = resize(10, 20);
    let mut c = rfb_reader::Reader::default();
    let Parse::Done(_, n) = c.next(&s, 4).unwrap() else {
        panic!()
    };
    assert_eq!(
        c.next(&s[n..], 4).unwrap(),
        Parse::Done(
            Event::DesktopSize {
                width: 10,
                height: 20
            },
            12
        )
    );
}
