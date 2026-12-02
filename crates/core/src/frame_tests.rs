//! Raw rectangles land where they say.

use super::Frame;

#[test]
fn bands_make_a_complete_frame() {
    let mut f = Frame::new(4, 3);
    assert!(!f.complete());
    f.apply_raw(0, 0, 4, 2, &[7u8; 4 * 2 * 4]).unwrap();
    assert!(!f.complete());
    f.apply_raw(
        0,
        2,
        4,
        1,
        &[1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0],
    )
    .unwrap();
    assert!(f.complete());
    assert_eq!(f.rgb(3, 2), [3, 2, 1]);
    assert_eq!(f.rgb(0, 0), [7, 7, 7]);
}

#[test]
fn a_rectangle_outside_is_refused() {
    let mut f = Frame::new(4, 3);
    assert!(f.apply_raw(2, 0, 4, 1, &[0; 16]).is_err());
}
