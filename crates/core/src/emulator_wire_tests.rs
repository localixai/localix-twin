//! Tests of the emulator's messages and the input translation.

use super::{Pointer, image, image_format, key_event};
use crate::proto::{Field, Writer, fields};

fn image_bytes(w: u64, h: u64, pixels: &[u8]) -> Vec<u8> {
    let format = Writer::new().uint(1, 2).uint(3, w).uint(4, h);
    Writer::new()
        .message(1, &format)
        .bytes(4, pixels)
        .uint(5, 7)
        .finish()
}

#[test]
fn an_image_reads_with_its_size() {
    let b = image_bytes(2, 1, &[1, 2, 3, 4, 5, 6]);
    let i = image(&b).unwrap();
    assert_eq!((i.width, i.height, i.rgb), (2, 1, &[1, 2, 3, 4, 5, 6][..]));
}

#[test]
fn an_image_of_the_wrong_length_is_refused() {
    assert!(image(&image_bytes(2, 2, &[0; 6])).is_err());
    assert!(image(&image_bytes(0, 0, &[])).is_err());
}

#[test]
fn the_format_asks_for_rgb888() {
    assert_eq!(fields(&image_format()).unwrap(), [Field::Uint(1, 2)]);
}

#[test]
fn a_press_moves_and_lifts_one_finger() {
    let mut p = Pointer::default();
    assert!(p.event(0, 5, 5).is_empty(), "hover makes nothing");
    let down = p.event(1, 10, 20);
    let moved = p.event(1, 11, 21);
    let up = p.event(0, 12, 22);
    assert!(p.event(0, 13, 23).is_empty());
    for c in [&down, &moved, &up] {
        assert_eq!(c.len(), 1);
    }
    fn finger(c: &[Vec<u8>]) -> Vec<Field<'_>> {
        let Field::Bytes(2, event) = fields(&c[0]).unwrap()[0] else {
            panic!("a touch event")
        };
        let Field::Bytes(1, t) = fields(event).unwrap()[0] else {
            panic!()
        };
        fields(t).unwrap()
    }
    assert_eq!(
        finger(&down),
        [Field::Uint(1, 10), Field::Uint(2, 20), Field::Uint(4, 1)]
    );
    assert_eq!(finger(&up), [Field::Uint(1, 12), Field::Uint(2, 22)]);
}

#[test]
fn wheel_bits_turn_the_wheel() {
    let mut p = Pointer::default();
    let c = p.event(16, 1, 1);
    assert_eq!(c.len(), 1);
    let Field::Bytes(6, w) = fields(&c[0]).unwrap()[0] else {
        panic!("a wheel event")
    };
    assert_eq!(
        fields(w).unwrap()[0],
        Field::Uint(2, (-120i64).cast_unsigned())
    );
}

#[test]
fn keys_go_by_their_web_names() {
    let inner = |c: &[u8]| match fields(c).unwrap()[0] {
        Field::Bytes(1, k) => k.to_vec(),
        other @ (Field::Bytes(..) | Field::Uint(..) | Field::Fixed(_)) => panic!("{other:?}"),
    };
    let name = |sym| {
        let c = inner(&key_event(true, sym).unwrap());
        fields(&c)
            .unwrap()
            .into_iter()
            .find_map(|f| match f {
                Field::Bytes(4 | 5, n) => Some(String::from_utf8(n.to_vec()).unwrap()),
                Field::Bytes(..) | Field::Uint(..) | Field::Fixed(_) => None,
            })
            .unwrap()
    };
    assert_eq!(name(0xff0d), "Enter");
    assert_eq!(name(0x41), "A");
    assert_eq!(name(0x1008_ff26), "GoBack");
    assert_eq!(name(0xffbe + 11), "F12");
    assert_eq!(
        name(0x0100_0000 + 0x0436),
        "\u{436}",
        "a letter no key types is text"
    );
    assert!(
        key_event(false, 0x0100_0436).is_none(),
        "text has no key up"
    );
    assert!(
        key_event(true, 0xfe03).is_none(),
        "a keysym Android has no use for"
    );
    let up = inner(&key_event(false, 0xff0d).unwrap());
    assert_eq!(fields(&up).unwrap()[0], Field::Uint(2, 1));
}
