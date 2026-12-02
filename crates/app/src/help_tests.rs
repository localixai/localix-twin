//! Tests of the help text: it ends with who makes the tool and where to buy the lab a coffee.

use super::TEXT;

/// The help ends with the paragraph `llx --help` ends with, as the lab's rule for a command line
/// product asks, and no line is wider than 99 columns.
#[test]
fn help_ends_with_the_cup_paragraph() {
    let paragraph = "twin is free and made by a small lab without investors. If it saves you time, you can buy us a\ncoffee: https://buymeacoffee.com/localix\n";
    assert!(
        TEXT.ends_with(&format!("\n{paragraph}")),
        "help ends with the paragraph"
    );
    assert!(
        TEXT.lines().all(|line| line.len() < 100),
        "no line reaches 100 columns"
    );
    assert_eq!(
        TEXT.matches("buymeacoffee").count(),
        1,
        "the cup is there once"
    );
}
