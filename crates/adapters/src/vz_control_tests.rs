//! Tests for the runner's control words.

use super::Command;

#[test]
fn every_command_reads_back_from_its_word() {
    for c in [Command::Stop, Command::Suspend, Command::Kill] {
        assert_eq!(Command::parse(c.as_str()), Some(c), "{}", c.as_str());
    }
    assert_eq!(Command::parse("ready"), None);
}
