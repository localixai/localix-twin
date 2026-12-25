//! `twin image prepare` and `twin image warm` (docs/CONTRACT.md T43, T65): a macOS image made ready,
//! and its new twins' quick start; the steps go to stderr, the answer to stdout. And `twin prune`,
//! what installs cut on the way left (T66).

use crate::cli::Args;
use crate::commands::{Done, out};
use serde_json::json;
use std::io::Write;
use twin_adapters::leftovers::{Pruned, size};
use twin_adapters::twins::Twins;
use twin_adapters::twins_prepare::Prepare;
use twin_core::bundle::{DisplaySize, INSTALL_MEMORY_MIB};
use twin_core::code::Failure;

/// How `image prepare` (and `image install`) make the ready image: `--memory`, `--display`,
/// `--timeout`.
pub(crate) fn prepare_how(a: &Args) -> Result<Prepare, Failure> {
    let num = |flag: &str, default: u64| {
        a.value(flag)
            .map_or(Ok(default), |t| crate::commands::num::<u64>(flag, t))
    };
    Ok(Prepare {
        cpus: None,
        memory_mib: num("--memory", INSTALL_MEMORY_MIB)?,
        display: crate::commands_vz::display(a)?.unwrap_or(DisplaySize::INSTALL),
        timeout: std::time::Duration::from_millis(num("--timeout", 2_700_000)?),
    })
}

/// Prepares `name` from `from`, each step said on stderr; answers the milliseconds it took.
fn run_prepare(twins: &mut Twins, name: &str, from: &str, how: &Prepare) -> Result<u128, Failure> {
    let start = twin_adapters::clock::now();
    twins.image_prepare_any(name, from, how, &mut |line| {
        let mut e = std::io::stderr();
        let _ = writeln!(e, "prepare: {line}");
    })?;
    Ok(start.elapsed().as_millis())
}

/// `twin image prepare`: a bare install made into the one ready image (T43).
pub(crate) fn prepare(twins: &mut Twins, a: &Args) -> Result<Done, Failure> {
    let name = a.at(0);
    let from = a.value("--from").ok_or_else(|| {
        Failure::usage("image prepare needs --from <image>, one `twin image install --bare` made")
    })?;
    let ms = run_prepare(twins, name, from, &prepare_how(a)?)?;
    out(
        json!({ "image": name, "ms": ms }),
        format!("image {name} prepared from {from} in {} s", ms / 1000),
    )
}

/// `twin image warm`: a macOS image's machine booted once and saved, for its new twins (T65).
pub(crate) fn warm(twins: &mut Twins, a: &Args) -> Result<Done, Failure> {
    let name = a.at(0);
    let ms = a
        .value("--timeout")
        .map_or(Ok(300_000), |t| crate::commands::num::<u64>("--timeout", t))?;
    twins.image_warm(name, std::time::Duration::from_millis(ms), &mut |line| {
        let _ = writeln!(std::io::stderr(), "warm: {line}");
    })?;
    out(
        json!({ "image": name, "warm": true }),
        format!("image {name} is warm: its new twins resume instead of booting"),
    )
}

/// `twin prune`: what interrupted installs left, removed only with `--yes` (T66).
pub(crate) fn prune(twins: &Twins, yes: bool) -> Result<Done, Failure> {
    let Pruned { leftovers, in_use } = twins.prune(yes)?;
    let mut lines: Vec<String> = leftovers
        .iter()
        .map(|l| format!("{}  {}", l.path.display(), size(l.bytes)))
        .collect();
    let all = size(leftovers.iter().map(|l| l.bytes).sum());
    lines.push(match (leftovers.is_empty(), yes) {
        (true, _) => "nothing is left over".into(),
        (false, true) => format!("removed, up to {all}"),
        (false, false) => {
            format!("up to {all} in all; nothing was removed: `twin prune --yes` removes these")
        }
    });
    lines.extend(in_use.iter().map(|path| {
        format!(
            "left alone, in use or written within the last minute: {}",
            path.display()
        )
    }));
    let listed: Vec<_> = leftovers
        .iter()
        .map(|l| json!({ "path": l.path.display().to_string(), "bytes": l.bytes }))
        .collect();
    let in_use: Vec<_> = in_use.iter().map(|p| p.display().to_string()).collect();
    out(
        json!({ "leftovers": listed, "inUse": in_use, "removed": yes }),
        lines.join("\n"),
    )
}
