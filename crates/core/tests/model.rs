//! Properties of the core for any input (LS-EVID-3): an RFB stream read in any split gives the
//! same events, shot pixels always map inside the screen, typing releases every key it presses;
//! and Windows' pieces (T57-T62): a FAT32 plan reads back, QMP cut anywhere reads the same, the
//! catalog picks what its model says, readiness holds exactly when every fact does.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::wildcard_enum_match_arm,
    reason = "a test's helpers: a panic is its failure"
)]

#[path = "model/fat32.rs"]
mod fat32;
#[path = "model/fat32_read.rs"]
mod fat32_read;
#[path = "model/qmp.rs"]
mod qmp;
#[path = "model/win.rs"]
mod win;

use proptest::prelude::*;
use twin_core::geometry::{Region, Shot, ShotSpec};
use twin_core::keys::type_text;
use twin_core::rfb_reader::{Event, Reader};
use twin_core::rfb_wire::Parse;

/// An update of `rects` Raw rectangles of 2x2 pixels, then a bell.
fn stream(rects: u8) -> Vec<u8> {
    let mut b = vec![0, 0, 0, rects];
    for i in 0..rects {
        b.extend_from_slice(&[0, i, 0, 0, 0, 2, 0, 2, 0, 0, 0, 0]);
        b.extend_from_slice(&[i; 16]);
    }
    b.push(2);
    b
}

/// The events read from `bytes` as they arrive in pieces cut at `cuts`.
fn read_in_pieces(bytes: &[u8], cuts: &[usize]) -> Vec<String> {
    let mut reader = Reader::default();
    let mut held: Vec<u8> = Vec::new();
    let mut out = Vec::new();
    let mut edges: Vec<usize> = cuts.iter().map(|c| c % (bytes.len() + 1)).collect();
    edges.push(bytes.len());
    edges.sort_unstable();
    let mut from = 0;
    for to in edges {
        held.extend_from_slice(&bytes[from..to]);
        from = to;
        loop {
            match reader.next(&held, 4).unwrap() {
                Parse::Need(_) => break,
                Parse::Done(e, n) => {
                    out.push(match e {
                        Event::Raw { x, y, data, .. } => format!("raw {x},{y} {}", data[0]),
                        other => format!("{other:?}"),
                    });
                    held.drain(..n);
                }
            }
        }
    }
    out
}

proptest! {
    #[test]
    fn a_stream_split_anywhere_reads_the_same(rects in 0u8..6, cuts in proptest::collection::vec(0usize..200, 0..8)) {
        let bytes = stream(rects);
        prop_assert_eq!(read_in_pieces(&bytes, &cuts), read_in_pieces(&bytes, &[]));
    }

    #[test]
    fn shot_pixels_map_inside_the_screen(
        w in 1u32..4000, h in 1u32..3000, max in 1u32..3000, x in -100.0f64..5000.0, y in -100.0f64..5000.0,
    ) {
        let shot = Shot::plan(w, h, &ShotSpec { region: None, scale: None, max }).unwrap();
        let (sx, sy) = shot.to_screen(x, y);
        prop_assert!(u32::from(sx) < w.max(1) && u32::from(sy) < h.max(1));
        prop_assert!(shot.width <= max.max(1) || shot.width == 1);
    }

    #[test]
    fn a_region_maps_its_origin_to_itself(x in 0u32..500, y in 0u32..500, rw in 1u32..500, rh in 1u32..500) {
        let spec = ShotSpec { region: Some(Region { x, y, w: rw, h: rh }), scale: Some(0.5), max: 1568 };
        let shot = Shot::plan(1000, 1000, &spec).unwrap();
        prop_assert_eq!(shot.to_screen(0.0, 0.0), (u16::try_from(x).unwrap(), u16::try_from(y).unwrap()));
    }

    #[test]
    fn typing_releases_every_key(text in "\\PC{0,40}") {
        let ev = type_text(&text);
        let downs = ev.iter().filter(|e| e.down).count();
        prop_assert_eq!(downs * 2, ev.len());
    }
}
