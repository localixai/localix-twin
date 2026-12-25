//! The `vz` engine (docs/CONTRACT.md T12): a twin is a VM of this Mac, its bundle in `vm/` of the
//! twin's folder. `up` starts a runner (`twin run <name>`, `vz_runner`) as its own process group,
//! so it outlives the command that started it, and returns once the runner says the machine runs.
//! `down` asks the runner through its control socket. The state is whether a live runner holds
//! the bundle.

use crate::clock::now;
use crate::engine::{Down, Engine, OnRun, TwinState, Up};
use crate::run_lock;
use crate::screen::Session;
use crate::twins::Twins;
use crate::vm_store::{self, LOG};
use crate::vz_runner::Options;
use crate::vz_runner::{self, Command};
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::{Duration, Instant};
use twin_core::bundle::{Bundle, RunRecord, Size};
use twin_core::code::{Code, Failure};
use twin_core::details::Machine;
use twin_core::record::{EngineKind, Os, Record};
use twin_core::url::ScreenUrl;

/// Apple's Virtualization framework on this Mac.
pub struct Vz;

fn vm(dir: &Path) -> PathBuf {
    dir.join("vm")
}

fn log_tail(path: &Path) -> String {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    lines
        .get(lines.len().saturating_sub(5)..)
        .unwrap_or_default()
        .join("\n")
}

/// Marks a machine whose disk approves the agent's screen captures.
pub(crate) const APPROVED: &str = "capture-approved";

/// Writes the agent's screen-capture approval onto a stopped machine's disk once (T43): a twin
/// made from an image prepared before the approval was, so its first recording never asks. A disk
/// that refuses the approval starts all the same.
fn approve_once(vm: &Path) -> Result<(), Failure> {
    let mark = vm.join(APPROVED);
    if mark.exists() {
        return Ok(());
    }
    let m = crate::vm_disk::Mounted::open(&vm.join(vm_store::DISK), &vm.join("mnt"))?;
    let wrote = crate::twins_prepare::approve_capture(m.root());
    m.close()?;
    note_approval(vm, wrote)
}

/// Marks the machine in `vm` as approved; or says in its log why it is not, and leaves it without
/// the mark, so `permissions` tells it (T41) and the next cold start tries again.
fn note_approval(vm: &Path, wrote: Result<(), Failure>) -> Result<(), Failure> {
    let (path, line) = match wrote {
        Ok(()) => (vm.join(APPROVED), String::new()),
        Err(e) => (
            vm.join(LOG),
            format!("the agent's captures are not approved: {}\n", e.message),
        ),
    };
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .and_then(|mut f| f.write_all(line.as_bytes()))
        .map_err(|e| Failure::new(Code::Engine, format!("{}: {e}", path.display())))
}

/// Refuses to suspend a `run` whose state cannot be saved.
fn saves(run: &RunRecord) -> Result<(), Failure> {
    if run.suspendable {
        return Ok(());
    }
    Err(Failure::new(
        Code::Unsupported,
        "a twin started with --share cannot be suspended: `twin down` shuts it down",
    ))
}

impl Engine for Vz {
    fn kind(&self) -> EngineKind {
        EngineKind::Vz
    }

    fn state(&self, _: &Record, dir: &Path, _: bool) -> TwinState {
        if vm_store::running(&vm(dir)).is_some() {
            TwinState::Running
        } else {
            TwinState::Stopped
        }
    }

    fn machine(&self, _: &Record, dir: &Path) -> Option<Machine> {
        Some(crate::vz_facts::machine(dir, &vm(dir)))
    }

    /// The mark `approve_once` leaves: a twin started by a `twin` older than the approval, and
    /// running since, has none, and its first capture asks on the screen.
    fn capture_approved(&self, rec: &Record, dir: &Path) -> Option<bool> {
        (rec.os == Os::Macos).then(|| vm(dir).join(APPROVED).exists())
    }

    fn up(&self, rec: &Record, dir: &Path, how: &Up) -> Result<(), Failure> {
        let vm = vm(dir);
        vm_store::read(&vm)?;
        let Some(_start) = run_lock::begin(&vm)? else {
            return Ok(());
        };
        let saved = vm.join(vm_store::STATE);
        if !how.shares.is_empty() && !how.fresh && saved.exists() {
            return Err(Failure::new(
                Code::Engine,
                "a suspended twin resumes without shared folders: `twin up` it first and stop it, \
                 or start afresh with --fresh",
            ));
        }
        // Held until the machine runs (T65).
        let _address = crate::vz_warm::before_start(
            dir.parent().unwrap_or(dir),
            &vm,
            !how.fresh && how.shares.is_empty(),
        )?;
        if rec.os == Os::Macos && (how.fresh || !saved.exists()) {
            approve_once(&vm)?;
        }
        start_runner(rec, &vm, how)
    }

    fn down(&self, rec: &Record, dir: &Path, how: Down) -> Result<(), Failure> {
        self.may_down(rec, dir, how)?;
        let vm = vm(dir);
        let run = match how {
            Down::Kill => run_lock::to_kill(&vm)?,
            Down::Stop | Down::Suspend => run_lock::to_stop(&vm),
        };
        let Some(run) = run else {
            return Ok(());
        };
        // Asked again: `to_stop` waited for a start that `may_down` found not yet running.
        if how == Down::Suspend {
            saves(&run)?;
        }
        let cmd = match how {
            Down::Stop => Command::Stop,
            Down::Suspend => Command::Suspend,
            Down::Kill => Command::Kill,
        };
        vz_runner::control(&vm, cmd)
    }

    /// Only a suspend asks what the machine is: one whose bundle is gone still stops.
    fn may_down(&self, _: &Record, dir: &Path, how: Down) -> Result<(), Failure> {
        if how != Down::Suspend {
            return Ok(());
        }
        let vm = vm(dir);
        let bundle = vm_store::read(&vm)?;
        if !bundle.can_suspend() {
            return Err(Failure::new(
                Code::Unsupported,
                format!(
                    "a {} twin cannot be suspended: the framework cannot restore its USB \
                     pointer; `twin down` shuts it down, and it starts again in about two \
                     seconds",
                    bundle.os().as_str()
                ),
            ));
        }
        vm_store::running(&vm).map_or(Ok(()), |run| saves(&run))
    }

    fn clone_bundle(&self, from: &Path, to: &Path, size: Size) -> Result<Bundle, Failure> {
        vm_store::clone(from, to, size)
    }

    fn agent_before_run(&self, dir: &Path) -> Option<String> {
        Some(format!("unix:{}", vm(dir).join(vm_store::AGENT).display()))
    }

    fn run(
        &self,
        home: PathBuf,
        rec: &Record,
        opts: Options,
        on_run: OnRun,
    ) -> Result<(), Failure> {
        Twins::run_from_main(home, rec.name.as_str().to_owned(), opts, on_run)
    }

    /// The guest announces its agent when it boots and the runner answers on that event; an
    /// agent older than this `twin` is then replaced (`refresh_agent`). A Linux guest's agent is up
    /// before its desktop, so that one is waited for too; a macOS image is saved settled (T43),
    /// but one that resumes has the time it was saved at until it is told (T65).
    fn wait_ready(&self, twins: &Twins, rec: &Record, within: Duration) -> Result<(), Failure> {
        let deadline = now() + within;
        crate::vz_ready::wait(&vm(&twins.store.dir(&rec.name)), within)?;
        twins.refresh_agent(rec.name.as_str())?;
        if rec.os == Os::Linux {
            return wait_panel(&rec.screen, deadline);
        }
        crate::vz_time::set(twins, rec.name.as_str());
        Ok(())
    }
}

/// How long a Linux guest whose agent is up may take to draw its desktop. Past it the twin is
/// ready all the same: an image without a desktop, or with a panel twin cannot tell, still works.
const DESKTOP: Duration = Duration::from_secs(8);

/// Waits, on the screen's updates, until the Linux image's panel is drawn, at most [`DESKTOP`].
fn wait_panel(screen: &ScreenUrl, deadline: Instant) -> Result<(), Failure> {
    let session = Session::connect(screen)?;
    match session.wait_for(
        deadline.min(now() + DESKTOP),
        twin_core::desktop::panel_drawn,
    ) {
        Err(f) if f.code != Code::Timeout => Err(f),
        Ok(()) | Err(_) => Ok(()),
    }
}

/// The runner's command line. The folders go as `up` got them, in one `--share`: a flag given
/// twice keeps its last value.
fn runner_args(name: &str, how: &Up) -> Vec<String> {
    let mut args = vec!["run".into(), name.into(), "--json".into()];
    if how.fresh {
        args.push("--fresh".into());
    }
    if !how.shares.is_empty() {
        args.extend(["--share".into(), how.shares.join(",")]);
    }
    args
}

/// Starts the runner of twin `rec` (`twin run <name>`) as its own process group, so it outlives
/// the command that started it, its stderr appended to the log in `vm`; returns once the
/// runner says the machine runs. Every engine that runs machines on this Mac starts it so.
///
/// # Errors
/// `engine` with the runner's own failure, or the log's last lines when it stopped saying none.
pub(crate) fn start_runner(rec: &Record, vm: &Path, how: &Up) -> Result<(), Failure> {
    let exe = std::env::current_exe()
        .map_err(|e| Failure::new(Code::Engine, format!("cannot find the twin binary: {e}")))?;
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(vm.join(LOG))
        .map_err(|e| Failure::new(Code::Engine, format!("cannot open the runner's log: {e}")))?;
    let mut cmd = std::process::Command::new(exe);
    cmd.args(runner_args(rec.name.as_str(), how));
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(log)
        .process_group(0)
        .spawn()
        .map_err(|e| Failure::new(Code::Engine, format!("cannot start the runner: {e}")))?;
    let first = child.stdout.take().and_then(|out| {
        let mut line = String::new();
        BufReader::new(out).read_line(&mut line).ok().map(|_| line)
    });
    let line = first.unwrap_or_default();
    let v: serde_json::Value = serde_json::from_str(line.trim()).unwrap_or_default();
    if v.get("ready").is_some() {
        // Waited for on the side: under a caller that lives on (`twin mcp`), a runner that ended
        // would stay a dead process with its number taken.
        crate::emulator_boot::go("twin-reap", move || {
            let _ = child.wait();
        });
        return Ok(());
    }
    let _ = child.wait();
    let message = v
        .pointer("/error/message")
        .and_then(serde_json::Value::as_str)
        .map_or_else(
            || format!("the runner stopped: {}", log_tail(&vm.join(LOG))),
            str::to_owned,
        );
    Err(Failure::new(Code::Engine, message))
}

#[cfg(test)]
#[path = "vz_engine_tests.rs"]
mod tests;
