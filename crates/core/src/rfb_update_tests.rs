//! Tests of what a served screen sends: it reads in twin's own client, and each pixel is written in
//! the format its client asked for.

use super::{Rect, resize, server_init, update};
use crate::pixels::{PixelFormat, WANTED};
use crate::rfb_reader::{self, Event};
use crate::rfb_wire::{self, Parse};

#[test]
fn the_init_reads_in_twins_client() {
    let b = server_init(1080, 2400, "twin android");
    let Parse::Done(init, n) = rfb_wire::server_init(&b).unwrap() else {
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
    let b = update(&px, 4, &[r], &WANTED);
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

#[test]
fn an_update_is_in_the_format_its_client_asked_for() {
    // Blue, green, red, padding: orange, then white.
    let px = [0, 128, 255, 0, 255, 255, 255, 0];
    let r = Rect {
        x: 0,
        y: 0,
        w: 2,
        h: 1,
    };
    let sent = |format: &PixelFormat| update(&px, 2, &[r], format)[16..].to_vec();
    let big = PixelFormat {
        big_endian: true,
        ..WANTED
    };
    assert_eq!(sent(&big), [0, 255, 128, 0, 0, 255, 255, 255]);
    let thousands = PixelFormat {
        bits_per_pixel: 16,
        depth: 16,
        red_max: 31,
        green_max: 63,
        blue_max: 31,
        red_shift: 11,
        green_shift: 5,
        blue_shift: 0,
        ..WANTED
    };
    let orange: u16 = 31 << 11 | 32 << 5;
    assert_eq!(sent(&thousands), [orange.to_le_bytes(), [255; 2]].concat());
    assert!(WANTED.writable() && big.writable() && thousands.writable());
    let mapped = PixelFormat {
        true_colour: false,
        ..WANTED
    };
    let too_wide = PixelFormat {
        bits_per_pixel: 16,
        ..WANTED
    };
    assert!(!mapped.writable() && !too_wide.writable());
}
