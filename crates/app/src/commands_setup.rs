//! `twin setup` and `twin doctor` (docs/CONTRACT.md T69, T70): what an OS's twins need, brought step by
//! step with the whole state said at each change, and what is wrong with the twins there are.

use crate::cli::Args;
use crate::commands::{Done, out};
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use twin_adapters::hang_up::reader_gone;
use twin_adapters::setup::Asked;
use twin_adapters::twins::Twins;
use twin_adapters::twins_linux::LinuxInstall;
use twin_core::code::{Code, Failure};
use twin_core::doctor;
use twin_core::record::Os;
use twin_core::setup::{self, Load, Setup, Step};

/// Says a setup's state for a person: a line for each step that is another than it was, its bytes
/// each tenth of the way.
#[derive(Default)]
struct Lines(Vec<Step>);

/// `step` with its bytes rounded down to a tenth of them.
fn rounded(step: &Step) -> Step {
    let mut s = step.clone();
    if let Load::Bytes { received, size } = &mut s.load {
        let tenth = (*size / 10).max(1);
        *received = *received / tenth * tenth;
    }
    s
}

impl Lines {
    fn news(&mut self, state: &Setup) -> Vec<String> {
        let now: Vec<Step> = state.steps.iter().map(rounded).collect();
        let was = std::mem::replace(&mut self.0, now.clone());
        now.iter()
            .filter(|s| !was.contains(s))
            .map(setup::line)
            .collect()
    }
}

/// `twin setup <linux|android|ios> [--check] [--accept-licenses]`: with `--check` how it stands, else
/// what is missing is brought. The answer is every state on standard output, so whoever reads it
/// leaving ends the work: what is done stays, and the next run goes on from it.
///
/// # Errors
/// `usage` for another OS, then the setup's failure.
pub(crate) fn setup(home: PathBuf, a: &Args) -> Result<Done, Failure> {
    let os = Os::parse(a.at(0))?;
    if a.has("--check") {
        let state = Twins::new(home).setup_look(os)?;
        return out(state.to_json(), state.lines());
    }
    let (accept, json) = (a.has("--accept-licenses"), a.json);
    let linux = LinuxInstall::standard(crate::commands_vz::guest_linux());
    let (tx, ended) = channel();
    let done = tx.clone();
    start("setup", move || {
        let mut lines = Lines::default();
        let mut tell = |state: &Setup| {
            let mut o = std::io::stdout().lock();
            // A reader that is gone is heard of below.
            let _ = if json {
                writeln!(o, "{}", state.to_json())
            } else {
                lines
                    .news(state)
                    .iter()
                    .try_for_each(|l| writeln!(o, "{l}"))
            }
            .and_then(|()| o.flush());
        };
        let asked = Asked {
            accept,
            linux: &linux,
        };
        let _ = done.send(Some(Twins::new(home).setup(os, &asked, &mut tell)));
    })?;
    start("setup-reader", move || {
        if reader_gone(&std::io::stdout()) {
            let _ = tx.send(None);
        }
    })?;
    match ended.recv() {
        Ok(Some(done)) => done.map(|()| Done::Exited(0)),
        Ok(None) | Err(_) => Err(Failure::new(
            Code::Engine,
            "nobody reads the setup's state any more: it goes on at the next run",
        )),
    }
}

fn start(name: &str, work: impl FnOnce() + Send + 'static) -> Result<(), Failure> {
    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(work)
        .map(drop)
        .map_err(|e| Failure::new(Code::Engine, format!("cannot start {name}: {e}")))
}

/// `twin doctor [--fix <id>] [--accept-licenses]`: what is wrong, or what is left of it once `id` is
/// mended; what is done for that is said on standard error.
///
/// # Errors
/// `usage` for an id that names no problem, then the failure of what mends it.
pub(crate) fn doctor(twins: &mut Twins, a: &Args) -> Result<Done, Failure> {
    let left = if let Some(id) = a.value("--fix") {
        let linux = LinuxInstall::standard(crate::commands_vz::guest_linux());
        let asked = Asked {
            accept: a.has("--accept-licenses"),
            linux: &linux,
        };
        let mut lines = Lines::default();
        twins.mend(id, &asked, &mut |state| {
            for line in lines.news(state) {
                let _ = writeln!(std::io::stderr(), "{line}");
            }
        })?
    } else {
        twins.doctor()?
    };
    out(doctor::to_json(&left), doctor::lines(&left))
}
