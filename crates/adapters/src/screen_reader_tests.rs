//! Tests of the bytes a screen's reader holds between two reads.

use super::{CHUNK, Inbox};
use std::io::Read;

/// A slow link: it writes over all the room it is given but says `each` bytes came, and counts
/// how much of the room had been cleared since its last read.
struct Slow {
    each: usize,
    cleared: usize,
}

impl Read for Slow {
    fn read(&mut self, room: &mut [u8]) -> std::io::Result<usize> {
        self.cleared += room.iter().filter(|b| **b == 0).count();
        room.fill(7);
        Ok(self.each)
    }
}

#[test]
fn a_large_picture_is_cleared_room_for_once() {
    let need = CHUNK * 8;
    let (mut inbox, mut link) = (
        Inbox::new(Vec::new()),
        Slow {
            each: CHUNK / 4,
            cleared: 0,
        },
    );
    while inbox.from(0).len() < need {
        inbox.fill(&mut link, need).unwrap();
    }
    assert!(
        link.cleared <= need + CHUNK,
        "{} bytes cleared",
        link.cleared
    );
}

#[test]
fn what_is_read_is_dropped_and_the_rest_stays_in_order() {
    let mut inbox = Inbox::new(vec![1, 2, 3]);
    assert_eq!(inbox.fill(&mut &[4u8, 5, 6][..], 5).unwrap(), 3);
    assert_eq!(inbox.from(0), [1, 2, 3, 4, 5, 6]);
    inbox.consume(4);
    assert_eq!((inbox.from(0), inbox.from(1)), (&[5u8, 6][..], &[6u8][..]));
    inbox.fill(&mut &[7u8][..], 3).unwrap();
    assert_eq!(inbox.from(0), [5, 6, 7]);
    inbox.consume(9);
    assert!(inbox.from(0).is_empty());
}
