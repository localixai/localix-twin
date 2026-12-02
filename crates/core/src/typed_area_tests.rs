//! Where typed text appeared: the box around the change, the pointer, the menu bar and noise left
//! out.
use super::*;

fn blank(w: usize, h: usize, grey: u8) -> Luma {
    Luma {
        width: w,
        height: h,
        px: vec![grey; w * h],
    }
}

fn paint(l: &mut Luma, x0: usize, y0: usize, x1: usize, y1: usize, grey: u8) {
    for y in y0..y1 {
        for x in x0..x1 {
            if let Some(p) = l.px.get_mut(y * l.width + x) {
                *p = grey;
            }
        }
    }
}

#[test]
fn text_that_appeared_is_boxed() {
    let before = blank(200, 100, 30);
    let mut after = before.clone();
    paint(&mut after, 40, 50, 120, 58, 220);
    let a = changed(&before, &after, None, 0.0).unwrap();
    assert_eq!((a.x0, a.y0, a.x1, a.y1), (40.0, 50.0, 120.0, 58.0));
}

#[test]
fn the_pointer_the_menu_bar_and_noise_are_left_out() {
    let before = blank(200, 100, 30);
    let mut after = before.clone();
    paint(&mut after, 40, 50, 120, 58, 220);
    paint(&mut after, 170, 80, 176, 90, 250);
    paint(&mut after, 150, 0, 190, 3, 250);
    paint(&mut after, 10, 20, 12, 22, 45);
    let a = changed(&before, &after, Some((173.0, 85.0)), 12.0).unwrap();
    assert_eq!((a.x0, a.y0, a.x1, a.y1), (40.0, 50.0, 120.0, 58.0));
}

#[test]
fn nothing_changed_or_different_sizes_give_none() {
    let before = blank(200, 100, 30);
    assert_eq!(changed(&before, &before.clone(), None, 0.0), None);
    assert_eq!(changed(&before, &blank(100, 100, 30), None, 0.0), None);
    assert_eq!(changed(&blank(0, 0, 0), &blank(0, 0, 0), None, 0.0), None);
}

#[test]
fn the_line_is_what_grew_not_the_results_below_or_an_icon_at_its_end() {
    // A search field: the query grows, results appear and change below it, an icon at the far
    // end of the field changes with them.
    let before = blank(200, 100, 30);
    let mut early = before.clone();
    paint(&mut early, 40, 20, 52, 28, 220);
    paint(&mut early, 30, 40, 170, 90, 90);
    paint(&mut early, 180, 20, 188, 28, 120);
    let mut after = early.clone();
    paint(&mut after, 52, 20, 100, 28, 220);
    paint(&mut after, 30, 40, 170, 60, 150);
    paint(&mut after, 180, 20, 188, 28, 200);
    let a = line(&before, &early, &after, None, 0.0).unwrap();
    assert_eq!((a.x0, a.y0, a.x1, a.y1), (40.0, 20.0, 100.0, 28.0));
}

#[test]
fn a_title_that_changed_with_the_first_key_is_left_out() {
    // A document: "Edited" appears in the title with the first key, the text grows below.
    let before = blank(200, 100, 30);
    let mut early = before.clone();
    paint(&mut early, 90, 8, 130, 14, 200);
    paint(&mut early, 20, 50, 30, 58, 220);
    let mut after = early.clone();
    paint(&mut after, 30, 50, 140, 58, 220);
    paint(&mut after, 20, 61, 60, 69, 220);
    let a = line(&before, &early, &after, None, 0.0).unwrap();
    assert_eq!((a.x0, a.y0, a.x1, a.y1), (20.0, 50.0, 140.0, 69.0));
}

#[test]
fn nothing_that_grew_gives_no_line() {
    let before = blank(200, 100, 30);
    let mut after = before.clone();
    paint(&mut after, 40, 50, 120, 58, 220);
    assert_eq!(line(&before, &after, &after, None, 0.0), None);
}
