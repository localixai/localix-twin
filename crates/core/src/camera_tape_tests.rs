//! The tape: lines read back as acts, timed from the video start, the sizes kept.
use super::*;

#[test]
fn a_tape_becomes_acts_timed_from_the_first_frame() {
    let tape = [
        point(1_000_100, 10, 20, (1512, 982)),
        press(1_000_500, 30, 40, (1512, 982)),
        typed(1_001_000, 1_002_000),
        "{\"at\":".to_string(),
    ]
    .join("\n");
    let v = acts_file(&tape, 1_000_000, (3024, 1964), 5000, 60);
    let a = read(&v).unwrap();
    assert_eq!(a.video, (3024, 1964));
    assert_eq!(a.screen, (1512, 982));
    assert_eq!(a.ms, 5000);
    assert_eq!(a.fps, 60);
    assert_eq!(
        a.acts,
        vec![
            Act::Point {
                t: 100.0,
                x: 10.0,
                y: 20.0
            },
            Act::Press {
                t: 500.0,
                x: 30.0,
                y: 40.0
            },
            Act::Type {
                t: 1000.0,
                until: 2000.0,
                area: None,
            },
        ]
    );
}

#[test]
fn an_empty_tape_still_gives_a_file_the_camera_reads() {
    let v = acts_file("", 0, (1280, 800), 1000, 30);
    let a = read(&v).unwrap();
    assert_eq!(
        (a.video, a.screen, a.acts.len()),
        ((1280, 800), (1280, 800), 0)
    );
}

#[test]
fn a_file_without_sizes_is_refused() {
    assert!(read(&serde_json::json!({ "acts": [] })).is_err());
}

#[test]
fn without_the_video_size_the_screen_s_is_taken() {
    let tape = point(10, 1, 2, (1512, 982));
    let a = read(&acts_file(&tape, 0, (0, 0), 1000, 60)).unwrap();
    assert_eq!((a.video, a.screen), ((1512, 982), (1512, 982)));
}
