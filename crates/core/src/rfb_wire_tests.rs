//! The handshake's pieces.

use super::{Parse, Security, security, security_result, server_init, version, vnc_response};
use crate::code::Code;

#[test]
fn the_known_vnc_vector() {
    // "password" over a zero challenge, as single DES with bit-reversed key bytes computes it.
    let out = vnc_response("password", &[0u8; 16]);
    assert_eq!(&out[..8], &[0xff, 0x97, 0x50, 0x2e, 0x94, 0x22, 0xf0, 0x89]);
    assert_eq!(out[..8], out[8..]);
}

#[test]
fn pieces_ask_for_what_they_need() {
    assert_eq!(version(b"RFB 003").unwrap(), Parse::Need(12));
    assert_eq!(version(b"RFB 003.008\n").unwrap(), Parse::Done((), 12));
    assert!(version(b"RFB 003.003\n").is_err());
    assert_eq!(security(&[2, 1]).unwrap(), Parse::Need(3));
    assert_eq!(security(&[1, 2]).unwrap(), Parse::Done(Security::Vnc, 2));
    assert!(security_result(&[0, 0, 0, 1, 0, 0, 0, 2, b'n', b'o']).is_err());
    assert!(matches!(server_init(&[0; 10]).unwrap(), Parse::Need(24)));
}

#[test]
fn a_desktop_larger_than_any_screen_is_refused() {
    let init = |w: u16, h: u16| {
        let mut b = [w.to_be_bytes(), h.to_be_bytes()].concat();
        b.resize(24, 0);
        server_init(&b)
    };
    assert!(matches!(init(16384, 16384), Ok(Parse::Done(..))));
    assert!(init(16385, 1080).is_err());
    assert!(init(1920, 65535).is_err());
}

#[test]
fn a_name_or_a_reason_of_any_length_is_not_waited_for() {
    let after = |head: &[u8]| [head, &[0xff; 4]].concat();
    assert!(server_init(&after(&[0; 20])).is_err());
    let refused = security_result(&after(&[0, 0, 0, 1])).unwrap_err();
    assert_eq!(refused.code, Code::Auth);
    assert!(security(&after(&[0])).is_err());
}
