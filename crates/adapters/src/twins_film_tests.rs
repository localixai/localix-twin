//! Tests of the film's answer.

use super::frames_in;

#[test]
fn a_part_counts_only_its_frames() {
    assert_eq!(frames_in(600, 60, None), 600);
    assert_eq!(frames_in(600, 60, Some((1000, 3000))), 120);
    assert_eq!(frames_in(600, 60, Some((9000, u64::MAX))), 60);
    assert_eq!(frames_in(600, 60, Some((20_000, 30_000))), 0);
}
