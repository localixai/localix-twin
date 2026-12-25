//! Properties of the core for any input (LS-EVID-3): an RFB stream read in any split gives the
//! same events, shot pixels always map inside the screen, typing releases every key it presses,
//! a live screen has at most two pictures out and always gets to its newest one.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::wildcard_enum_match_arm,
    reason = "a test's helpers: a panic is its failure"
)]

use proptest::prelude::*;
use twin_core::geometry::{Region, Shot, ShotSpec};
use twin_core::keys::type_text;
use twin_core::rfb_reader::{Event, Reader};
use twin_core::rfb_wire::Parse;
use twin_core::view_flow::{Flow, OUT};
use twin_core::view_wire::{self, Ask};

/// An update of `rects` Raw rectangles of 2x2 pixels.
fn update(rects: u8) -> Vec<u8> {
    let mut b = vec![0, 0, 0, rects];
    for i in 0..rects {
        b.extend_from_slice(&[0, i, 0, 0, 0, 2, 0, 2, 0, 0, 0, 0]);
        b.extend_from_slice(&[i; 16]);
    }
    b
}

/// An update, a cut text of `text` zeros, which read as messages would be updates, a bell and the
/// update again.
fn stream(rects: u8, text: u8) -> Vec<u8> {
    let mut b = update(rects);
    b.extend_from_slice(&[3, 0, 0, 0, 0, 0, 0, text]);
    b.extend(vec![0; usize::from(text)]);
    b.push(2);
    b.extend(update(rects));
    b
}

/// The events for the frame read from `bytes` as they arrive in pieces cut at `cuts`.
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
                    match e {
                        Event::Raw { x, y, data, .. } => {
                            out.push(format!("raw {x},{y} {}", data[0]));
                        }
                        Event::Other => {}
                        event => out.push(format!("{event:?}")),
                    }
                    held.drain(..n);
                }
            }
        }
    }
    out
}

proptest! {
    #[test]
    fn a_stream_split_anywhere_reads_the_same(rects in 0u8..6, text in 0u8..60, cuts in proptest::collection::vec(0usize..400, 0..8)) {
        let bytes = stream(rects, text);
        let whole = read_in_pieces(&bytes, &[]);
        prop_assert_eq!(whole.len(), 2 * (usize::from(rects) + 2));
        prop_assert_eq!(read_in_pieces(&bytes, &cuts), whole);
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

    #[test]
    fn a_live_screen_shows_the_present(acts in proptest::collection::vec((0u8..7, 0u32..12), 0..200)) {
        let mut flow = Flow::default();
        // The model: the last picture made and the last one that no longer counts as out.
        let (mut last, mut drawn) = (0u32, 0u32);
        for (act, n) in acts {
            match act {
                0..=2 => flow.changed(),
                3 => { drawn = drawn.max(last.saturating_sub(n)); flow.ask(Ask::Drawn(last.saturating_sub(n))); }
                4 => flow.ask(Ask::Pause),
                5 => { flow.ask(Ask::Resume); drawn = last; }
                _ => { flow.ask(Ask::KeyFrame); drawn = last; }
            }
            if let Some(t) = flow.take() {
                prop_assert_eq!(t.number, last + 1);
                last = t.number;
                prop_assert!(!flow.paused());
            }
            prop_assert!(usize::try_from(last - drawn).unwrap() <= OUT);
        }
        flow.ask(Ask::Resume);
        prop_assert!(flow.take().is_some());
        flow.ask(Ask::Drawn(u32::MAX));
        prop_assert!(flow.take().is_none());
    }

    #[test]
    fn a_picture_fits_its_viewer(w in 1u32..9000, h in 1u32..9000, vw in 1u32..9000, vh in 1u32..9000) {
        let mut flow = Flow::default();
        flow.ask(Ask::Size(vw, vh));
        let (pw, ph) = flow.fit((w, h));
        prop_assert!(pw % 2 == 0 && ph % 2 == 0 && pw >= 2 && ph >= 2);
        prop_assert!(pw <= w.max(2) && ph <= h.max(2), "never enlarged: {pw}x{ph} of {w}x{h}");
    }

    #[test]
    fn a_viewers_bytes_never_break_the_reader(bytes in proptest::collection::vec(any::<u8>(), 0..64), kind in 0u8..32) {
        let _ = view_wire::read(&bytes);
        let mut m = u32::try_from(bytes.len() + 1).unwrap().to_be_bytes().to_vec();
        m.push(kind);
        m.extend(&bytes);
        let used = view_wire::read(&m).unwrap().map(|(_, used)| used);
        prop_assert_eq!(used, Some(m.len()));
    }
}
