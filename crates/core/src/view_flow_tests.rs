//! Tests of the rule of the live screen (T68): what is made is the newest picture, never one that
//! waited, and a still or unseen screen makes none.

use super::{Flow, Take};
use crate::view_wire::Ask;

fn started() -> Flow {
    let mut f = Flow::default();
    assert_eq!(
        f.take(),
        Some(Take {
            number: 1,
            key: true
        }),
        "the first picture is due at once and decodes by itself"
    );
    f.ask(Ask::Drawn(1));
    f
}

#[test]
fn a_still_screen_makes_nothing() {
    let mut f = started();
    assert_eq!(f.take(), None);
    f.ask(Ask::Drawn(1));
    assert_eq!(f.take(), None);
}

#[test]
fn two_are_out_at_most_and_the_changes_meanwhile_are_one_picture() {
    let mut f = started();
    for n in 2..=3 {
        f.changed();
        assert_eq!(
            f.take(),
            Some(Take {
                number: n,
                key: false
            })
        );
    }
    for _ in 0..40 {
        f.changed();
        assert_eq!(f.take(), None, "both are still on the way");
    }
    f.ask(Ask::Drawn(2));
    assert_eq!(f.take().map(|t| t.number), Some(4), "one, the newest");
    assert_eq!(f.take(), None);
    f.ask(Ask::Drawn(4));
    assert_eq!(f.take(), None, "nothing changed since");
}

#[test]
fn drawn_stands_for_every_picture_before_it() {
    let mut f = started();
    f.changed();
    f.take();
    f.changed();
    f.take();
    f.ask(Ask::Drawn(3));
    f.changed();
    assert!(f.take().is_some());
    f.changed();
    assert!(f.take().is_some());
}

#[test]
fn a_viewer_that_looks_away_costs_nothing_and_comes_back_to_a_key_picture() {
    let mut f = started();
    f.changed();
    f.take();
    f.changed();
    f.take();
    f.ask(Ask::Pause);
    f.changed();
    assert_eq!(f.take(), None);
    assert!(f.paused());
    // The two that were out were never drawn: the tab was hidden.
    f.ask(Ask::Resume);
    assert!(f.take().is_some_and(|t| t.key));
    f.changed();
    assert!(f.take().is_some_and(|t| !t.key));
}

#[test]
fn a_key_picture_asked_for_comes_from_a_still_screen_too_but_not_to_a_paused_viewer() {
    let mut f = started();
    f.ask(Ask::KeyFrame);
    assert!(f.take().is_some_and(|t| t.key));
    f.ask(Ask::Pause);
    f.ask(Ask::KeyFrame);
    assert_eq!(f.take(), None);
}

#[test]
fn a_picture_the_encoder_let_go_is_made_again() {
    let mut f = started();
    f.changed();
    f.take();
    f.dropped(2);
    assert_eq!(f.take().map(|t| t.number), Some(3));
}

#[test]
fn another_size_is_a_picture_of_a_still_screen_and_the_same_one_is_none() {
    let mut f = started();
    f.ask(Ask::Size(402, 874));
    assert!(f.take().is_some());
    f.ask(Ask::Size(402, 874));
    assert_eq!(f.take(), None);
    f.ask(Ask::Size(0, 874));
    assert_eq!(f.take(), None, "no size at all");
}

#[test]
fn the_picture_keeps_the_screens_shape_and_is_never_enlarged() {
    let fit = |size: Option<(u32, u32)>, screen| {
        let mut f = Flow::default();
        if let Some((w, h)) = size {
            f.ask(Ask::Size(w, h));
        }
        f.fit(screen)
    };
    let phone = (1206, 2622);
    assert_eq!(fit(None, phone), phone);
    assert_eq!(fit(Some((5000, 5000)), phone), phone);
    assert_eq!(fit(Some((804, 5000)), phone), (804, 1748));
    assert_eq!(fit(Some((5000, 1311)), phone), (602, 1310));
    assert_eq!(fit(None, (1081, 2401)), (1080, 2400), "even sides");
    assert_eq!(
        fit(Some((8, 8)), phone),
        (64, 138),
        "what the encoder takes"
    );
    let (w, h) = fit(None, (5120, 2880));
    assert!(
        w <= 4096 && w.div_ceil(16) * h.div_ceil(16) <= 36_864,
        "{w}x{h}"
    );
}

#[test]
fn a_device_with_no_picture_yet_is_waited_for_without_asking_again() {
    let mut f = Flow::default();
    let t = f.take().unwrap();
    f.waits(t);
    assert_eq!(f.take(), None);
    f.changed();
    assert_eq!(f.take(), Some(t), "still the first");
}
