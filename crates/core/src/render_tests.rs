//! Crops are exact; halving averages.

use super::render;
use crate::frame::Frame;
use crate::geometry::{Region, Shot, ShotSpec};

fn checker() -> Frame {
    let mut f = Frame::new(4, 2);
    let mut data = Vec::new();
    for i in 0..8u8 {
        let v = if i % 2 == 0 { 200 } else { 100 };
        data.extend_from_slice(&[v, v, v, 0]);
    }
    f.apply_raw(0, 0, 4, 2, &data).unwrap();
    f
}

#[test]
fn scale_one_is_exact() {
    let f = checker();
    let shot = Shot::plan(
        4,
        2,
        &ShotSpec {
            region: Some(Region {
                x: 1,
                y: 0,
                w: 2,
                h: 1,
            }),
            ..ShotSpec::default()
        },
    )
    .unwrap();
    assert_eq!(render(&f, &shot), vec![100, 100, 100, 200, 200, 200]);
}

#[test]
fn half_scale_averages() {
    let f = checker();
    let shot = Shot::plan(
        4,
        2,
        &ShotSpec {
            scale: Some(0.5),
            ..ShotSpec::default()
        },
    )
    .unwrap();
    assert_eq!(render(&f, &shot), vec![150, 150, 150, 150, 150, 150]);
}
