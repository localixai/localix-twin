//! Shot sizes and the map back to the screen.

use super::{Region, Shot, ShotSpec};

#[test]
fn the_default_max_fits_2048_to_1568() {
    let s = Shot::plan(2048, 1536, &ShotSpec::default()).unwrap();
    assert_eq!((s.width, s.height), (1568, 1176));
    assert!((s.scale - 0.765_625).abs() < 1e-9);
}

#[test]
fn a_small_screen_is_not_enlarged() {
    let s = Shot::plan(
        400,
        300,
        &ShotSpec {
            max: 1000,
            ..ShotSpec::default()
        },
    )
    .unwrap();
    assert_eq!((s.width, s.height, s.scale), (400, 300, 1.0));
}

#[test]
fn region_then_scale_maps_back() {
    let spec = ShotSpec {
        region: Some(Region {
            x: 100,
            y: 100,
            w: 400,
            h: 300,
        }),
        scale: Some(0.5),
        max: 1568,
    };
    let s = Shot::plan(800, 600, &spec).unwrap();
    assert_eq!((s.width, s.height), (200, 150));
    assert_eq!(s.to_screen(10.0, 20.0), (120, 140));
}

#[test]
fn a_region_outside_the_screen_is_refused() {
    let spec = ShotSpec {
        region: Some(Region {
            x: 700,
            y: 0,
            w: 200,
            h: 10,
        }),
        ..ShotSpec::default()
    };
    assert!(Shot::plan(800, 600, &spec).is_err());
}

#[test]
fn a_region_in_a_full_shots_pixels_is_cut_from_the_screen_pixels_under_it() {
    // A 3024x1964 Retina screen shot at --max 1512: half scale, shot pixels are points.
    let full = Shot::plan(
        3024,
        1964,
        &ShotSpec {
            max: 1512,
            ..ShotSpec::default()
        },
    )
    .unwrap();
    let r = full.region_to_screen(Region {
        x: 100,
        y: 50,
        w: 200,
        h: 120,
    });
    assert_eq!(
        r,
        Region {
            x: 200,
            y: 100,
            w: 400,
            h: 240
        }
    );
    assert_eq!(Shot::identity(800, 600).region_to_screen(r), r);
}

#[test]
fn a_shot_fits_only_the_screen_size_it_was_taken_of() {
    let s = Shot::identity(1920, 1200);
    assert!(s.fits(1920, 1200));
    assert!(!s.fits(3024, 1964));
}
