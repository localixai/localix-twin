//! Tests of the grammar: the help, the site's page of commands and an unknown command's answer
//! keep up with it.

use super::{Spec, parse, public};
use crate::help::TEXT;

/// The site's page that promises every command.
const PAGE: &str = include_str!("../../../site/content/docs/commands.md");

/// Whether `entry`, what follows a `twin `, is about this command.
fn is_about(spec: &Spec, entry: &str) -> bool {
    entry
        .strip_prefix(&spec.words.join(" "))
        .is_some_and(|after| after.is_empty() || after.starts_with(char::is_whitespace))
}

/// The help's words on one command: from each `twin <command>` to the next `twin `.
fn entries(spec: &Spec) -> Vec<&'static str> {
    TEXT.split("twin ").filter(|e| is_about(spec, e)).collect()
}

/// The page's usages of one command: its code spans that begin with `twin <command>`.
fn usages(spec: &Spec) -> Vec<&'static str> {
    PAGE.split('`')
        .filter_map(|span| span.strip_prefix("twin "))
        .filter(|e| is_about(spec, e))
        .collect()
}

/// Whether `text` holds `flag` whole, not as the beginning of a longer one.
fn names(text: &str, flag: &str) -> bool {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .any(|word| word == flag)
}

/// `twin help` is the reference in the terminal (T39): it shows every flag of every command.
#[test]
fn the_help_shows_every_flag_at_its_command() {
    for spec in public() {
        let shown = entries(spec).concat();
        for flag in spec.values.iter().chain(spec.switches) {
            assert!(
                names(&shown, flag),
                "twin {} {flag} is in the help",
                spec.words.join(" ")
            );
        }
        let last = spec.words.last().copied().unwrap_or_default();
        assert!(names(TEXT, last), "{last} is in the help");
    }
}

/// The Commands page says "every command" (LS-DOC-5): it shows each one with all its flags.
#[test]
fn the_commands_page_shows_every_command_and_flag() {
    let mut missing = Vec::new();
    for spec in public() {
        let command = spec.words.join(" ");
        let shown = usages(spec);
        if shown.is_empty() {
            missing.push(command);
            continue;
        }
        let shown = shown.join(" ");
        for flag in spec.values.iter().chain(spec.switches) {
            if !names(&shown, flag) {
                missing.push(format!("{command} {flag}"));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "site/content/docs/commands.md leaves out: {missing:#?}"
    );
}

/// An unknown command's answer names every command a person may give, and no internal one.
#[test]
fn an_unknown_command_names_every_known_one() {
    let said = parse(&["frobnicate".to_owned()])
        .err()
        .map(|(f, _)| f.message)
        .unwrap_or_default();
    let (_, list) = said.split_once(": twin ").unwrap_or_default();
    let list: Vec<&str> = list
        .trim_end_matches("; see `twin help`")
        .split(", ")
        .collect();
    let known: Vec<String> = public().map(|s| s.words.join(" ")).collect();
    assert_eq!(list, known);
    assert!(!list.contains(&"run") && !list.contains(&"record pump"));
}
