//! Tests of the host's frame encoder on made-up pictures: what it keeps, what it drops, and the
//! MP4 it hands to its sink.

use super::FrameEncoder;
use crate::record_spec::{Codec, Piece, Sink};
use std::sync::{Arc, Mutex, PoisonError};

fn picture(w: u32, h: u32, shade: u8) -> Vec<u8> {
    let n = usize::try_from(w * h).unwrap_or(0);
    let mut px = Vec::with_capacity(n * 4);
    for i in 0..n {
        let v = u8::try_from(i % 251).unwrap_or(0).wrapping_add(shade);
        px.extend_from_slice(&[v, shade, 255 - v, 0]);
    }
    px
}

fn encoder(w: u32, h: u32) -> (FrameEncoder, Arc<Mutex<Vec<u8>>>) {
    let out = Arc::new(Mutex::new(Vec::new()));
    let into = Arc::clone(&out);
    let sink: Sink = Box::new(move |piece| {
        if let Piece::Bytes(b) = piece {
            into.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .extend_from_slice(b);
        }
    });
    (FrameEncoder::new(Codec::H264, 30, w, h, sink).unwrap(), out)
}

#[test]
fn pictures_become_an_mp4_timed_by_their_stamps() {
    let (mut enc, out) = encoder(64, 48);
    let mut kept = 0;
    // As a screen gives them, one every 20 ms: an encoder fed in real time drops what it has no
    // room for. The pause is a deadline nobody ends early.
    let (_never, pause) = std::sync::mpsc::channel::<()>();
    for i in 0..20u8 {
        let px = picture(64, 48, i * 10);
        let _ = pause.recv_timeout(std::time::Duration::from_millis(20));
        if enc.push(&px, 64, 48, 64 * 4, 1_000 + u64::from(i) * 50) == Ok(true) {
            kept += 1;
        }
    }
    assert!(kept >= 18, "the encoder took {kept} of 20");
    let stats = enc.finish().unwrap();
    assert_eq!((stats.width, stats.height), (64, 48));
    assert_eq!(stats.frames, kept);
    assert_eq!(stats.ms, 950, "from the first picture's stamp to the last");
    let bytes = out.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(bytes.get(4..8), Some(&b"ftyp"[..]), "an MP4 file");
}

#[test]
fn a_late_stamp_or_another_size_is_dropped() {
    let (mut enc, _out) = encoder(65, 49);
    assert_eq!(enc.size(), (64, 48), "an odd size is made even");
    let px = picture(65, 49, 0);
    assert_eq!(enc.push(&px, 65, 49, 65 * 4, 100), Ok(true));
    assert_eq!(
        enc.push(&px, 65, 49, 65 * 4, 100),
        Ok(false),
        "not later than the last"
    );
    let other = picture(80, 60, 0);
    assert_eq!(
        enc.push(&other, 80, 60, 80 * 4, 200),
        Ok(false),
        "another size"
    );
    assert!(
        enc.push(&px[..10], 65, 49, 65 * 4, 300).is_err(),
        "too few bytes for its size"
    );
    assert!(enc.finish().is_ok());
}

#[test]
fn nothing_pushed_is_no_video() {
    let (enc, _out) = encoder(32, 32);
    assert!(enc.finish().is_err());
}
