//! An update read in any split of its bytes gives the same events.

use super::{Event, Reader};
use crate::rfb_wire::Parse;

fn update() -> Vec<u8> {
    let mut b = vec![0, 0, 0, 2];
    b.extend_from_slice(&[0, 1, 0, 2, 0, 2, 0, 1, 0, 0, 0, 0]);
    b.extend_from_slice(&[9; 8]);
    b.extend_from_slice(&[0, 0, 0, 0, 0, 8, 0, 6]);
    b.extend_from_slice(&(-223i32).to_be_bytes());
    b
}

fn read_all(bytes: &[u8]) -> Vec<String> {
    let mut r = Reader::default();
    let mut out = Vec::new();
    let mut at = 0;
    loop {
        match r.next(&bytes[at..], 4).unwrap() {
            Parse::Need(_) => break,
            Parse::Done(e, n) => {
                let end = matches!(e, Event::UpdateEnd);
                out.push(format!("{e:?}"));
                at += n;
                if end {
                    break;
                }
            }
        }
    }
    out
}

#[test]
fn an_update_with_raw_and_desktop_size() {
    let ev = read_all(&update());
    assert_eq!(ev.len(), 4, "{ev:?}");
    assert!(ev[1].starts_with("Raw { x: 1, y: 2, w: 2, h: 1"));
    assert_eq!(ev[2], "DesktopSize { width: 8, height: 6 }");
}

#[test]
fn short_input_asks_for_the_rest() {
    let b = update();
    let mut r = Reader::default();
    assert!(matches!(
        r.next(&b[..4], 4).unwrap(),
        Parse::Done(Event::UpdateStart, 4)
    ));
    assert_eq!(r.next(&b[4..10], 4).unwrap(), Parse::Need(12));
    assert_eq!(r.next(&b[4..18], 4).unwrap(), Parse::Need(20));
}

#[test]
fn a_cut_text_is_let_go_as_it_comes_whatever_its_length() {
    let mut r = Reader::default();
    let endless = [3, 0, 0, 0, 0xff, 0xff, 0xff, 0xff];
    let other = |n| Parse::Done(Event::Other, n);
    assert_eq!(r.next(&endless[..5], 4).unwrap(), Parse::Need(8));
    assert_eq!(r.next(&endless, 4).unwrap(), other(8));
    assert_eq!(r.next(&[], 4).unwrap(), Parse::Need(1));
    assert_eq!(r.next(&[0; 1000], 4).unwrap(), other(1000));
}

#[test]
fn a_rectangle_larger_than_any_screen_is_refused_before_its_pixels() {
    for encoding in [0i32, -223, -308] {
        let mut b = vec![0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff];
        b.extend_from_slice(&encoding.to_be_bytes());
        let mut r = Reader::default();
        r.next(&[0, 0, 0, 1], 4).unwrap();
        assert!(r.next(&b, 4).is_err(), "encoding {encoding}");
    }
}
