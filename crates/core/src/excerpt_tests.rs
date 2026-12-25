//! What is kept of a long output.
use super::{EXCERPT, excerpt};

#[test]
fn a_short_output_is_left_whole() {
    let text = "a".repeat(EXCERPT);
    assert_eq!(excerpt(&text), text);
}

#[test]
fn a_long_output_keeps_both_ends_and_counts_the_middle() {
    let text = format!("first{}last", "é".repeat(EXCERPT));
    let cut = excerpt(&text);
    assert!(
        cut.starts_with("firsté") && cut.ends_with("élast"),
        "{}",
        cut.len()
    );
    let kept: usize = cut
        .lines()
        .filter(|l| !l.starts_with('['))
        .map(str::len)
        .sum();
    assert!(kept <= EXCERPT);
    assert!(cut.contains(&format!("[... {} bytes left out ...]", text.len() - kept)));
}
