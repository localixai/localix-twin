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
