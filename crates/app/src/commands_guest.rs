//! The commands run inside a guest (docs/CONTRACT.md T21, T44): the agent itself, and the
//! display's modes, which the agent's style steps set.

use crate::cli::Args;
#[cfg(unix)]
use crate::commands::{Done, out};
#[cfg(unix)]
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use twin_adapters::agent_gate::{self, Gate};
use twin_adapters::agent_server::Agent;
#[cfg(unix)]
use twin_adapters::guest_display;
use twin_core::code::Failure;
#[cfg(unix)]
use twin_core::display::parse_size;
use twin_core::url::AgentUrl;

/// Serves the agent: prints where, says it is up to `--announce` when named, then answers until
/// killed, only to the token kept in `--token-file` when named (T24, T64); `home` is where shell
/// commands start by default.
///
/// # Errors
/// `usage` without `--listen`, for an `--announce` that is not `tcp://host:port` or a token file
/// holding something else; binding's failure.
pub(crate) fn guest(
    a: &Args,
    home: Option<PathBuf>,
    print: impl FnOnce(&str),
) -> Result<(), Failure> {
    let listen = a
        .value("--listen")
        .ok_or_else(|| Failure::usage("guest serve needs --listen <url>"))?;
    let to = a
        .value("--announce")
        .map(|u| match AgentUrl::parse(u)? {
            AgentUrl::Tcp { host, port, .. } => Ok(format!("{host}:{port}")),
            AgentUrl::Unix { .. } | AgentUrl::Vsock { .. } => {
                Err(Failure::usage("--announce takes tcp://host:port"))
            }
        })
        .transpose()?;
    let gate: Arc<Gate> = match a.value("--token-file") {
        Some(f) => Gate::from_file(&PathBuf::from(f))?,
        None => Gate::open(),
    };
    let agent = Agent::bind(listen)?;
    print(&agent.url());
    if let Some(to) = to {
        agent_gate::announce(&to, Arc::clone(&gate));
    }
    agent.serve(home, &gate);
    Ok(())
}

/// `twin guest display`: the modes, or with `--set` the one a size means, set unless `--dry-run`.
///
/// # Errors
/// `usage` for a bad size or one with no mode, `unsupported` without a display, `engine`.
#[cfg(unix)]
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
