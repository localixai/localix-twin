//! Tests of the server's side: what a client sends reads back, split anywhere, of the version it
//! speaks.

use super::{Incoming, Reader, Version};
use crate::pixels::WANTED;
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
            Incoming::Version(Version::V38),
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

/// macOS's Screen Sharing says 3.3 to a server that is not a Mac, and that version has no choice of
/// security: the server names the type and its challenge follows, then the client's answer.
#[test]
fn a_client_of_3_3_is_told_the_security_type_and_answers_the_challenge_next() {
    let mut b = b"RFB 003.003\n".to_vec();
    b.extend([9u8; 16]);
    b.push(1);
    let read = [
        Incoming::Version(Version::V33),
        Incoming::Response([9; 16]),
        Incoming::Init,
    ];
    for step in [1, 5, b.len()] {
        assert_eq!(read_all(&b, step), read, "split every {step} bytes");
    }
    assert_eq!(Version::V33.security(), [0, 0, 0, 2]);
    assert_eq!(Version::V33.refused(), [0, 0, 0, 1], "3.3 has no reason");
    assert_eq!(Version::V37.security(), [1, 2]);
    assert_eq!(Version::V37.refused().len(), 4);
    assert!(Version::V38.refused().ends_with(b"wrong password"));
}

#[test]
fn a_version_unknown_to_the_protocol_is_3_3_and_another_protocol_is_refused() {
    let read = |v: &[u8; 12]| Reader::new().next(v);
    for (said, version) in [
        (b"RFB 003.005\n", Version::V33),
        (b"RFB 003.007\n", Version::V37),
        (b"RFB 003.889\n", Version::V38),
    ] {
        let expected = Parse::Done(Incoming::Version(version), 12);
        assert_eq!(read(said).unwrap(), expected);
    }
    assert!(read(b"RFB 004.000\n").is_err());
    assert!(read(b"GET / HTTP/1").is_err());
    let mut r = Reader::new();
    r.next(b"RFB 003.008\n").unwrap();
    assert!(r.next(&[1]).is_err(), "no authentication is not offered");
}
