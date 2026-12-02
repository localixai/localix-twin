//! The commands run inside a guest (docs/CONTRACT.md T21, T44): the agent itself, and the
//! display's modes, which the agent's style steps set.

use crate::cli::Args;
use crate::commands::{Done, out};
use serde_json::{Value, json};
use std::path::PathBuf;
use twin_adapters::agent_server::Agent;
use twin_adapters::guest_display;
use twin_core::code::Failure;
use twin_core::display::parse_size;

/// Serves the agent: prints where, then answers until killed; `home` is where shell commands
/// start by default.
///
/// # Errors
/// `usage` without `--listen`, or binding's failure.
pub(crate) fn guest(
    a: &Args,
    home: Option<PathBuf>,
    announce: impl FnOnce(&str),
) -> Result<(), Failure> {
    let listen = a
        .value("--listen")
        .ok_or_else(|| Failure::usage("guest serve needs --listen <url>"))?;
    let agent = Agent::bind(listen)?;
    announce(&agent.url());
    agent.serve(home);
    Ok(())
}

/// `twin guest display`: the modes, or with `--set` the one a size means, set unless `--dry-run`.
///
/// # Errors
/// `usage` for a bad size or one with no mode, `unsupported` without a display, `engine`.
pub(crate) fn display(a: &Args) -> Result<Done, Failure> {
    if let Some(size) = a.value("--set") {
        let (w, h) = parse_size(size)?;
        let dry = a.has("--dry-run");
        let m = guest_display::set(w, h, dry)?;
        let verb = if dry { "would set" } else { "set" };
        return out(
            json!({ "set": m.to_json() }),
            format!("{verb} {}", m.text()),
        );
    }
    let (now, all) = guest_display::read()?;
    let lines: Vec<String> = all.iter().map(twin_core::display::Mode::text).collect();
    out(
        json!({ "current": now.to_json(), "modes": all.iter().map(|m| m.to_json()).collect::<Vec<Value>>() }),
        format!("now: {}\n{}", now.text(), lines.join("\n")),
    )
}
