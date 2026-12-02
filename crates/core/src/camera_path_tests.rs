//! Where the live camera goes: in for actions, out when quiet, after the pointer, softly, inside
//! the frame.
use super::*;
use crate::camera::{Area, Aspect};

const VIDEO: (u32, u32) = (3000, 2000);

fn lens(zoom: f64, aspect: Aspect) -> Lens {
    Lens { zoom, aspect }
}

fn inside(c: &Crop) -> bool {
    c.x >= -1e-6 && c.y >= -1e-6 && c.x + c.w <= 3000.0 + 1e-6 && c.y + c.h <= 2000.0 + 1e-6
}

#[test]
fn with_nothing_done_the_whole_frame_is_filmed() {
    let crops = path(&[], lens(1.8, Aspect::Source), VIDEO, VIDEO, 2000, 30);
    assert_eq!(crops.len(), 60);
    for c in &crops {
        assert!(
            (c.w - 3000.0).abs() < 1e-6 && (c.h - 2000.0).abs() < 1e-6,
            "{c:?}"
        );
    }
}

#[test]
fn a_press_brings_the_camera_in_before_it_and_out_after() {
    let acts = [
        Act::Point {
            t: 0.0,
            x: 2400.0,
            y: 400.0,
        },
        Act::Press {
            t: 3000.0,
            x: 2400.0,
            y: 400.0,
        },
    ];
    let crops = path(&acts, lens(2.0, Aspect::Source), VIDEO, VIDEO, 9000, 60);
    let at = |ms: usize| crops[ms * 60 / 1000];
    assert!(
        (at(1000).w - 3000.0).abs() < 1.0,
        "still out a while before: {:?}",
        at(1000)
    );
    let pressed = at(3000);
    assert!(pressed.w < 1700.0, "in by the press: {pressed:?}");
    assert!(
        pressed.x + pressed.w / 2.0 > 1800.0,
        "towards the press: {pressed:?}"
    );
    assert!(
        (at(8900).w - 3000.0).abs() < 5.0,
        "out again once quiet: {:?}",
        at(8900)
    );
}

#[test]
fn every_crop_stays_inside_the_frame_and_keeps_its_shape() {
    let acts = [
        Act::Press {
            t: 500.0,
            x: 0.0,
            y: 0.0,
        },
        Act::Point {
            t: 1500.0,
            x: 3000.0,
            y: 2000.0,
        },
        Act::Press {
            t: 1600.0,
            x: 3000.0,
            y: 2000.0,
        },
        Act::Type {
            t: 2000.0,
            until: 4000.0,
            area: None,
        },
    ];
    for aspect in [Aspect::Source, Aspect::Wide, Aspect::Tall, Aspect::Square] {
        let crops = path(&acts, lens(3.0, aspect), VIDEO, VIDEO, 7000, 60);
        let ratio = crops[0].w / crops[0].h;
        for c in &crops {
            assert!(inside(c), "{aspect:?} {c:?}");
            assert!((c.w / c.h - ratio).abs() < 1e-6, "{aspect:?} {c:?}");
        }
    }
}

#[test]
fn a_tall_film_follows_the_pointer_across_a_wide_screen() {
    let acts = [
        Act::Point {
            t: 0.0,
            x: 200.0,
            y: 1000.0,
        },
        Act::Point {
            t: 2000.0,
            x: 2800.0,
            y: 1000.0,
        },
    ];
    let crops = path(&acts, lens(1.0, Aspect::Tall), VIDEO, VIDEO, 5000, 30);
    let first = crops[0];
    let last = crops[crops.len() - 1];
    assert!(
        (first.h - 2000.0).abs() < 1e-6,
        "the full height: {first:?}"
    );
    assert!(first.x < 100.0, "starts at the pointer: {first:?}");
    assert!(last.x + last.w > 2900.0, "ends at it: {last:?}");
}

#[test]
fn acts_on_a_smaller_screen_land_on_the_video_in_proportion() {
    let acts = [Act::Press {
        t: 1000.0,
        x: 1400.0,
        y: 900.0,
    }];
    let a = path(
        &acts,
        lens(2.0, Aspect::Source),
        VIDEO,
        (1500, 1000),
        2000,
        30,
    );
    let b = path(
        &acts.map(|_| Act::Press {
            t: 1000.0,
            x: 2800.0,
            y: 1800.0,
        }),
        lens(2.0, Aspect::Source),
        VIDEO,
        VIDEO,
        2000,
        30,
    );
    assert_eq!(a, b);
}

#[test]
fn the_same_acts_always_give_the_same_film() {
    let acts = [
        Act::Press {
            t: 700.0,
            x: 1200.0,
            y: 300.0,
        },
        Act::Type {
            t: 900.0,
            until: 1900.0,
            area: None,
        },
    ];
    let l = lens(1.8, Aspect::Wide);
    assert_eq!(
        path(&acts, l, VIDEO, VIDEO, 4000, 60),
        path(&acts, l, VIDEO, VIDEO, 4000, 60)
    );
}

fn centre(c: &Crop) -> (f64, f64) {
    (c.x + c.w / 2.0, c.y + c.h / 2.0)
}

#[test]
fn moves_start_and_end_softly_never_jumping() {
    let acts = [
        Act::Point {
            t: 0.0,
            x: 300.0,
            y: 300.0,
        },
        Act::Press {
            t: 2000.0,
            x: 2600.0,
            y: 1700.0,
        },
        Act::Press {
            t: 6500.0,
            x: 400.0,
            y: 300.0,
        },
    ];
    let crops = path(&acts, lens(2.0, Aspect::Source), VIDEO, VIDEO, 10000, 60);
    // How far the picture moves from one frame to the next: the centre and the width.
    let speed: Vec<f64> = crops
        .windows(2)
        .map(|w| {
            let (a, b) = (centre(&w[0]), centre(&w[1]));
            (b.0 - a.0).hypot(b.1 - a.1) + (w[1].w - w[0].w).abs()
        })
        .collect();
    let top = speed.iter().copied().fold(0.0, f64::max);
    assert!(top > 5.0, "it moves: {top}");
    for w in speed.windows(2) {
        assert!(
            (w[1] - w[0]).abs() < top * 0.12,
            "no jump in speed: {w:?} of {top}"
        );
    }
}

fn typed(area: Area) -> [Act; 2] {
    [
        Act::Press {
            t: 500.0,
            x: 1500.0,
            y: 1500.0,
        },
        Act::Type {
            t: 800.0,
            until: 4000.0,
            area: Some(area),
        },
    ]
}

#[test]
fn typed_text_that_fits_is_filmed_whole() {
    let area = Area {
        x0: 200.0,
        y0: 600.0,
        x1: 500.0,
        y1: 640.0,
    };
    let crops = path(
        &typed(area),
        lens(2.2, Aspect::Tall),
        VIDEO,
        VIDEO,
        6000,
        60,
    );
    let c = crops[4500 * 60 / 1000];
    assert!(c.x < 200.0 && c.x + c.w > 500.0, "the line is in: {c:?}");
    assert!(c.y < 600.0 && c.y + c.h > 640.0, "{c:?}");
}

#[test]
fn a_line_longer_than_the_crop_is_followed_as_it_is_typed() {
    let area = Area {
        x0: 100.0,
        y0: 600.0,
        x1: 2600.0,
        y1: 640.0,
    };
    let crops = path(
        &typed(area),
        lens(2.2, Aspect::Tall),
        VIDEO,
        VIDEO,
        6000,
        60,
    );
    let start = crops[1300 * 60 / 1000];
    let end = crops[4700 * 60 / 1000];
    assert!(
        start.x <= 100.0,
        "its start is in when typing begins: {start:?}"
    );
    assert!(end.x + end.w >= 2600.0, "its end is in once typed: {end:?}");
    assert!(
        end.x > start.x + 1000.0,
        "it moved along: {start:?} {end:?}"
    );
}

#[test]
fn actions_close_together_keep_the_camera_in() {
    let acts = [
        Act::Press {
            t: 1000.0,
            x: 1000.0,
            y: 800.0,
        },
        Act::Press {
            t: 3800.0,
            x: 1200.0,
            y: 900.0,
        },
    ];
    let crops = path(&acts, lens(2.0, Aspect::Source), VIDEO, VIDEO, 6000, 60);
    for ms in (1000..3800).step_by(100) {
        let c = crops[ms * 60 / 1000];
        assert!(c.w < 1700.0, "still in at {ms} ms: {c:?}");
    }
}

#[test]
fn a_spring_lands_on_the_same_place_at_any_frame_rate() {
    let (mut a, mut b) = (Spring::new(0.0), Spring::new(0.0));
    for _ in 0..60 {
        a.step(100.0, PAN, 1.0 / 60.0);
    }
    for _ in 0..30 {
        b.step(100.0, PAN, 1.0 / 30.0);
    }
    assert!(
        (a.at - b.at).abs() < 1e-9 && (a.speed - b.speed).abs() < 1e-9,
        "{a:?} {b:?}"
    );
}
