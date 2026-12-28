//! The command line's grammar (docs/CONTRACT.md §3): each command's positionals and flags, read
//! strictly. `--json` goes anywhere before `--`; what follows `--` is the program's own; a
//! negative number is a value, not a flag.

use std::collections::BTreeMap;
use twin_core::code::Failure;

/// One command's shape.
struct Spec {
    words: &'static [&'static str],
    positionals: usize,
    values: &'static [&'static str],
    switches: &'static [&'static str],
    rest: bool,
}

const fn spec(
    words: &'static [&'static str],
    positionals: usize,
    values: &'static [&'static str],
    switches: &'static [&'static str],
) -> Spec {
    Spec {
        words,
        positionals,
        values,
        switches,
        rest: false,
    }
}

const SPECS: &[Spec] = &[
    spec(&["version"], 0, &[], &[]),
    spec(&["attach"], 1, &["--screen", "--agent", "--os"], &[]),
    spec(&["list"], 0, &[], &[]),
    spec(&["show"], 1, &[], &[]),
    spec(&["open"], 1, &[], &[]),
    spec(&["view"], 1, &[], &[]),
    spec(&["rm"], 1, &[], &[]),
    spec(
        &["screenshot"],
        1,
        &["-o", "--scale", "--max", "--region", "--space"],
        &[],
    ),
    spec(
        &["click"],
        3,
        &["--button", "--space", "--glide"],
        &["--double"],
    ),
    spec(&["move"], 3, &["--space", "--glide"], &[]),
    spec(&["do"], 2, &[], &[]),
    spec(
        &["record", "start"],
        1,
        &["--to", "--fps", "--codec", "--zoom", "--aspect"],
        &["--cursor", "--no-cursor", "--clicks", "--camera"],
    ),
    spec(&["record", "stop"], 1, &[], &[]),
    spec(&["record", "status"], 1, &[], &[]),
    spec(
        &["record", "camera"],
        1,
        &[
            "--preset", "--zoom", "--aspect", "--from", "--to", "--out", "--codec",
        ],
        &["--keep-pauses"],
    ),
    spec(
        &["record", "sheet"],
        1,
        &["--count", "--width", "--out"],
        &[],
    ),
    spec(&["record", "pump"], 4, &[], &[]),
    spec(&["type"], 2, &["--cps"], &[]),
    spec(&["key"], 2, &[], &[]),
    spec(&["scroll"], 4, &["--dx", "--space"], &[]),
    spec(&["drag"], 5, &["--space", "--glide"], &[]),
    spec(&["wait"], 1, &["--idle", "--timeout"], &[]),
    Spec {
        words: &["exec"],
        positionals: 1,
        values: &["--timeout", "--cwd"],
        switches: &[],
        rest: true,
    },
    Spec {
        words: &["sh"],
        positionals: 1,
        values: &["--cwd", "--env", "--timeout"],
        switches: &["--sudo"],
        rest: true,
    },
    spec(&["put"], 3, &[], &[]),
    spec(&["get"], 3, &[], &[]),
    spec(&["permissions"], 1, &[], &[]),
    spec(&["style", "plan"], 1, &["--os"], &[]),
    spec(&["style", "apply"], 2, &[], &[]),
    spec(&["guest", "serve"], 0, &["--listen"], &[]),
    spec(&["guest", "display"], 0, &["--set"], &["--dry-run"]),
    spec(&["mcp"], 0, &[], &[]),
    spec(&["bench"], 0, &[], &[]),
    spec(&["prune"], 0, &[], &["--yes"]),
    spec(&["setup"], 1, &[], &["--check", "--accept-licenses"]),
    spec(&["doctor"], 0, &["--fix"], &["--accept-licenses"]),
    spec(
        &["create"],
        1,
        &["--from", "--os", "--cpus", "--memory", "--display"],
        &[],
    ),
    spec(
        &["up"],
        1,
        &["--share", "--timeout"],
        &["--fresh", "--wait"],
    ),
    spec(&["down"], 1, &[], &["--suspend", "--force"]),
    spec(&["run"], 1, &["--share"], &["--fresh"]),
    spec(
        &["image", "make"],
        1,
        &["--from", "--cpus", "--memory", "--display"],
        &[],
    ),
    spec(
        &["image", "install"],
        1,
        &[
            "--os",
            "--ipsw",
            "--disk",
            "--cpus",
            "--memory",
            "--display",
            "--timeout",
        ],
        &["--keep-ipsw", "--bare"],
    ),
    spec(
        &["image", "prepare"],
        1,
        &["--from", "--memory", "--display", "--timeout"],
        &[],
    ),
    spec(&["image", "warm"], 1, &["--timeout"], &[]),
    spec(&["image", "list"], 0, &[], &[]),
    spec(&["image", "rm"], 1, &[], &[]),
];

/// What twin starts itself: no person or agent asks for these, so no list names them.
const INTERNAL: &[&[&str]] = &[&["run"], &["record", "pump"]];

/// The commands a person may give.
fn public() -> impl Iterator<Item = &'static Spec> {
    SPECS.iter().filter(|s| !INTERNAL.contains(&s.words))
}

/// A command line, read.
#[derive(Debug, Default)]
pub(crate) struct Args {
    /// The command's words, `style plan` as two.
    pub(crate) command: Vec<&'static str>,
    /// Its positionals, in order.
    pub(crate) pos: Vec<String>,
    /// Its flags with values.
    pub(crate) values: BTreeMap<&'static str, String>,
    /// Its switches given.
    pub(crate) switches: Vec<&'static str>,
    /// What came after `--`.
    pub(crate) rest: Vec<String>,
    /// `--json` was given.
    pub(crate) json: bool,
}

impl Args {
    /// A flag's value.
    #[must_use]
    pub(crate) fn value(&self, flag: &str) -> Option<&str> {
        self.values.get(flag).map(String::as_str)
    }

    /// A positional.
    #[must_use]
    pub(crate) fn at(&self, i: usize) -> &str {
        self.pos.get(i).map_or("", String::as_str)
    }

    /// Whether a switch was given.
    #[must_use]
    pub(crate) fn has(&self, switch: &str) -> bool {
        self.switches.contains(&switch)
    }
}

fn is_flag(token: &str) -> bool {
    token.starts_with('-')
        && token.len() > 1
        && !token
            .chars()
            .nth(1)
            .is_some_and(|c| c.is_ascii_digit() || c == '.')
}

/// Reads `argv` (without the program's name).
///
/// # Errors
/// `usage` naming what is wrong; `json` tells whether to answer in JSON even so.
pub(crate) fn parse(argv: &[String]) -> Result<Args, (Failure, bool)> {
    let (head, rest) = match argv.iter().position(|a| a == "--") {
        Some(i) => (
            argv.get(..i).unwrap_or_default(),
            argv.get(i + 1..).unwrap_or_default().to_vec(),
        ),
        None => (argv, Vec::new()),
    };
    let json = head.iter().any(|a| a == "--json");
    let words: Vec<&str> = head
        .iter()
        .filter(|a| !is_flag(a))
        .map(String::as_str)
        .collect();
    let Some(spec) = SPECS
        .iter()
        .filter(|s| words.starts_with(s.words))
        .max_by_key(|s| s.words.len())
    else {
        let what = words.first().copied().unwrap_or("");
        let known: Vec<String> = public().map(|s| s.words.join(" ")).collect();
        return Err((
            Failure::usage(format!(
                "unknown command {what:?}: twin {}; see `twin help`",
                known.join(", ")
            )),
            json,
        ));
    };
    let usage = |m: String| (Failure::usage(m), json);
    let mut out = Args {
        command: spec.words.to_vec(),
        rest,
        json,
        ..Args::default()
    };
    let mut skip = spec.words.len();
    let mut tokens = head.iter();
    while let Some(t) = tokens.next() {
        if t == "--json" {
            continue;
        }
        if let Some(flag) = spec.values.iter().find(|f| **f == t) {
            let v = tokens
                .next()
                .ok_or_else(|| usage(format!("{t} needs a value")))?;
            out.values.insert(flag, v.clone());
        } else if let Some(sw) = spec.switches.iter().find(|f| **f == t) {
            out.switches.push(sw);
        } else if is_flag(t) {
            return Err(usage(format!(
                "unknown flag {t} for twin {}; see `twin help`",
                spec.words.join(" ")
            )));
        } else if skip > 0 {
            skip -= 1;
        } else {
            out.pos.push(t.clone());
        }
    }
    if out.pos.len() != spec.positionals {
        return Err(usage(format!(
            "twin {} takes {} argument(s), got {}",
            spec.words.join(" "),
            spec.positionals,
            out.pos.len()
        )));
    }
    if spec.rest && out.rest.is_empty() {
        return Err(usage(format!(
            "twin {} needs a command after --",
            spec.words.join(" ")
        )));
    }
    Ok(out)
}

#[cfg(test)]
#[path = "cli_tests.rs"]
mod tests;
