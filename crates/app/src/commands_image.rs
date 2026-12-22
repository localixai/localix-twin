//! `twin image prepare` and `twin image warm` (docs/CONTRACT.md T43, T65): a macOS image made ready,
//! and its new twins' quick start; the steps go to stderr, the answer to stdout.

use crate::cli::Args;
use crate::commands::{Done, out};
use serde_json::json;
use std::io::Write;
use twin_adapters::twins::Twins;
use twin_adapters::twins_prepare::Prepare;
use twin_core::bundle::DisplaySize;
use twin_core::code::Failure;

/// How `image prepare` (and `image install`) make the ready image: `--memory`, `--display`,
/// `--timeout`.
pub(crate) fn prepare_how(a: &Args) -> Result<Prepare, Failure> {
    let num = |flag: &str, default: u64| {
        a.value(flag)
            .map_or(Ok(default), |t| crate::commands::num::<u64>(flag, t))
    };
    Ok(Prepare {
        memory_mib: num("--memory", 4096)?,
        display: crate::commands_vz::display(a)?.unwrap_or(DisplaySize::INSTALL),
        timeout: std::time::Duration::from_millis(num("--timeout", 2_700_000)?),
    })
}

/// Prepares `name` from `from`, each step said on stderr; answers the milliseconds it took.
pub(crate) fn run_prepare(
    twins: &mut Twins,
    name: &str,
    from: &str,
    how: &Prepare,
) -> Result<u128, Failure> {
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
