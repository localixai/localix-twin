//! Tests of the Protocol Buffers writer and reader and gRPC's frame.

use super::{Field, Writer, fields, frame, unframe};

#[test]
fn a_written_message_reads_back_field_by_field() {
    let inner = Writer::new().uint(1, 2);
    let m = Writer::new()
        .uint(1, 300)
        .int(2, -1)
        .bytes(4, b"hi")
        .message(5, &inner)
        .uint(6, 0)
        .finish();
    let f = fields(&m).unwrap();
    assert_eq!(f[0], Field::Uint(1, 300));
    assert_eq!(f[1], Field::Uint(2, u64::MAX));
    assert_eq!(f[2], Field::Bytes(4, b"hi"));
    assert_eq!(f[3], Field::Bytes(5, &[8, 2]));
    assert_eq!(f.len(), 4, "a zero varint is not written");
}

#[test]
fn the_emulators_image_header_reads() {
    // The first bytes of a real getScreenshot answer: Image{format{width 1080, height 2400}…}.
    let head = [
        0x0a, 0x09, 0x18, 0xb8, 0x08, 0x20, 0xe0, 0x12, 0x2a, 0x01, 0x00,
    ];
    let f = fields(&head).unwrap();
    let Field::Bytes(1, format) = f[0] else {
        panic!("{f:?}")
    };
    assert_eq!(
        fields(format).unwrap()[..2],
        [Field::Uint(3, 1080), Field::Uint(4, 2400)]
    );
}

#[test]
fn cut_or_wrong_bytes_are_errors() {
    assert!(fields(&[0x08]).is_err());
    assert!(fields(&[0x0a, 0x05, 1]).is_err());
    assert!(fields(&[0x0b]).is_err());
    assert!(fields(&[0x80; 11]).is_err());
}

#[test]
fn frames_wrap_and_unwrap() {
    let f = frame(b"abc");
    assert_eq!(f, [0, 0, 0, 0, 3, b'a', b'b', b'c']);
    assert_eq!(unframe(&f).unwrap(), Some((&b"abc"[..], 8)));
    assert_eq!(unframe(&f[..6]).unwrap(), None);
    assert_eq!(unframe(&f[..3]).unwrap(), None);
    assert!(unframe(&[1, 0, 0, 0, 0]).is_err());
}
