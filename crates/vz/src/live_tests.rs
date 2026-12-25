//! Tests of the live encoder on this Mac's own hardware, from memory shared as the Android
//! emulator shares it: what comes out decodes from its first picture, one goes in for one out.

use super::{Encoded, LiveEncoder, OnEncoded};
use crate::picture::{Colours, Shared, Turn};
use std::io::Write;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

enum Out {
    Picture(u32, Option<Vec<u8>>, Vec<u8>),
    Dropped(u32),
}

fn sink() -> (OnEncoded, Receiver<Out>) {
    let (tx, rx) = channel();
    let tx = Mutex::new(tx);
    let sink: OnEncoded = Arc::new(move |e| {
        let _ = tx.lock().unwrap().send(match e {
            Encoded::Picture {
                number,
                description,
                bytes,
                made: _,
            } => Out::Picture(number, description, bytes.to_vec()),
            Encoded::Dropped { number } => Out::Dropped(number),
        });
    });
    (sink, rx)
}

fn memory(name: &str, w: u32, h: u32) -> (Shared, std::fs::File) {
    let path = std::env::temp_dir().join(format!("twin-live-{name}-{}", std::process::id()));
    let shared = Shared::new(&path, usize::try_from(w * h * 4).unwrap()).unwrap();
    let file = std::fs::File::options().write(true).open(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    (shared, file)
}

fn next(rx: &Receiver<Out>) -> (u32, Option<Vec<u8>>, Vec<u8>) {
    match rx.recv_timeout(Duration::from_secs(10)).unwrap() {
        Out::Picture(number, description, bytes) => (number, description, bytes),
        Out::Dropped(number) => panic!("picture {number} was let go"),
    }
}

/// The types of the units of an AVCC picture, each behind its length.
fn units(mut b: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some((n, rest)) = b.split_first_chunk::<4>() {
        let (unit, rest) = rest.split_at(usize::try_from(u32::from_be_bytes(*n)).unwrap());
        out.push(unit[0] & 0x1f);
        b = rest;
    }
    out
}

#[test]
fn the_first_picture_decodes_alone_and_the_rest_build_on_it() {
    let (w, h) = (320, 640);
    let (mut shared, mut file) = memory("first", w, h);
    let (sink, rx) = sink();
    let mut enc = LiveEncoder::new((160, 320), Colours::Standard, sink).unwrap();
    assert!(enc.makes((160, 320), Colours::Standard));
    for number in 1..=6u32 {
        let shade = u8::try_from(number * 30).unwrap();
        file.write_all(&vec![shade; 4096]).unwrap();
        let picture = shared.picture(w, h).unwrap();
        assert_eq!(picture.size(), (w, h));
        enc.encode(
            &picture,
            number,
            f64::from(number) * 16.0,
            number == 1 || number == 5,
        )
        .unwrap();
        let (n, description, bytes) = next(&rx);
        assert_eq!(n, number, "one out for one in, at once");
        let alone = number == 1 || number == 5;
        assert_eq!(description.is_some(), alone, "picture {number}");
        assert_eq!(units(&bytes).contains(&5), alone, "picture {number}");
        if let Some(d) = description {
            assert_eq!((d[0], d[1]), (1, 0x64), "an avcC record of High profile");
        }
    }
}

#[test]
fn a_turned_device_is_encoded_upright() {
    let (mut shared, _file) = memory("turned", 320, 640);
    let (sink, rx) = sink();
    let mut picture = shared.picture(320, 640).unwrap();
    picture.turn = Turn::Left;
    assert_eq!(picture.size(), (640, 320));
    let mut enc = LiveEncoder::new((640, 320), Colours::Wide, sink).unwrap();
    enc.encode(&picture, 1, 0.0, true).unwrap();
    assert!(next(&rx).1.is_some());
}

#[test]
fn memory_too_small_for_a_picture_is_refused() {
    let (mut shared, _file) = memory("small", 64, 64);
    assert!(shared.picture(65, 64).is_err());
    assert!(shared.picture(0, 64).is_err());
    assert!(shared.picture(64, 64).is_ok());
}
