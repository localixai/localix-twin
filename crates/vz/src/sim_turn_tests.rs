//! Tests of the message that turns a device: each word where iOS reads it.

use super::{Held, message};

#[test]
fn the_message_says_its_size_its_port_and_which_way() {
    for (held, way) in [(Held::Upright, 1), (Held::Side, 3)] {
        let m = message(4711, held);
        assert_eq!((m[0], m[1], m[2], m[5]), (0x13, 108, 4711, 0x7b));
        assert_eq!((m[6], m[18], m[19]), (0x2_0032, 4, way));
        assert_eq!(
            m.iter().filter(|w| **w != 0).count(),
            7,
            "the rest is nothing"
        );
    }
}
