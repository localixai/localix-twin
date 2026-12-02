//! The handshake's pieces.

use super::{Parse, Security, security, security_result, server_init, version, vnc_response};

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
    assert!(matches!(server_init(&[0; 10]), Parse::Need(24)));
}
