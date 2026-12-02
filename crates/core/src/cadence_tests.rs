//! Paced typing: its rate, its rhythm, its pauses.

use super::paced;
use crate::keys::type_text;

#[test]
fn it_types_the_same_keys_as_typing_at_once() {
    let text = "Hello, World!\n";
    let keys: Vec<_> = paced(text, 12)
        .unwrap()
        .into_iter()
        .map(|t| t.event)
        .collect();
    assert_eq!(keys, type_text(text));
}

#[test]
fn the_rate_sets_the_mean_gap() {
    let text = "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz";
    let last = paced(text, 20).unwrap().last().unwrap().at_ms;
    let mean = f64::from(last) / 51.0;
    assert!((mean - 50.0).abs() < 6.0, "mean gap {mean} ms at 20 cps");
}

#[test]
fn the_same_text_has_the_same_rhythm_and_gaps_vary() {
    let a = paced("the same text", 10).unwrap();
    assert_eq!(a, paced("the same text", 10).unwrap());
    let starts: Vec<u32> = a.iter().step_by(2).map(|t| t.at_ms).collect();
    let gaps: Vec<u32> = starts.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(gaps.iter().any(|g| *g != gaps[0]), "{gaps:?}");
    assert!(gaps.iter().all(|g| (75..=200).contains(g)), "{gaps:?}");
}

#[test]
fn a_space_is_followed_by_a_longer_pause() {
    let ev = paced("aaaa aaaa", 10).unwrap();
    let starts: Vec<u32> = ev.iter().step_by(2).map(|t| t.at_ms).collect();
    let after_space = starts[5] - starts[4];
    let plain = starts[2] - starts[1];
    assert!(after_space > plain, "{starts:?}");
}

#[test]
fn a_rate_out_of_range_is_usage() {
    assert!(paced("x", 0).is_err());
    assert!(paced("x", 101).is_err());
}
