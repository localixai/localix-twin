//! The `emulator` engine (docs/CONTRACT.md T60): a twin is an Android Virtual Device of this Mac,
//! its own copy-on-write clone in `vm/` of the twin's folder, run by the SDK's emulator. `up`
//! starts a runner (`twin run <name>`, `emulator_runner`) as its own process group, as `vz` does,
//! and returns once the device has booted and its screen and agent answer. `down` asks the runner
//! through its control socket. The state is whether a live runner holds the device; an emulator whose
//! runner died is ended before anything else is done with it (`emulator_left`).

use crate::emulator_left;
use crate::engine::{Down, Engine, OnRun, TwinState, Up};
use crate::run_lock;
use crate::twins::Twins;
use crate::vm_store;
use crate::vz_runner::Options;
use nix::sys::signal::Signal;
use std::path::{Path, PathBuf};
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_core::record::{EngineKind, Record};

/// The `emulator` engine.
pub struct Emulator;

fn vm(dir: &Path) -> PathBuf {
    dir.join("vm")
}

/// Ends an emulator whose runner died as `how` says. Its state cannot be saved, as nothing speaks
/// to it, so a suspend leaves it running and says so.
fn end_left(vm: &Path, how: Down) -> Result<(), Failure> {
    let signal = match how {
        Down::Suspend if emulator_left::find(vm)?.is_some() => {
            return Err(Failure::new(
                Code::Engine,
                "the twin's runner has died, so its state cannot be saved: `twin down` without \
                 --suspend stops the device",
            ));
        }
        Down::Stop | Down::Suspend => Signal::SIGTERM,
        Down::Kill => Signal::SIGKILL,
    };
    emulator_left::end(vm, signal)
}

impl Engine for Emulator {
    fn kind(&self) -> EngineKind {
        EngineKind::Emulator
    }

    fn state(&self, _: &Record, dir: &Path, _: bool) -> TwinState {
        if vm_store::running(&vm(dir)).is_some() {
            TwinState::Running
        } else {
            TwinState::Stopped
        }
    }

    fn up(&self, rec: &Record, dir: &Path, how: &Up) -> Result<(), Failure> {
        if !how.shares.is_empty() {
            return Err(Failure::new(
                Code::Unsupported,
                "an Android twin shares no folders: `twin put` copies files in",
            ));
        }
        let Some(_start) = run_lock::begin(&vm(dir))? else {
            return Ok(());
        };
        emulator_left::end(&vm(dir), Signal::SIGTERM)?;
        crate::vz_engine::start_runner(rec, &vm(dir), how)
    }

    fn down(&self, _: &Record, dir: &Path, how: Down) -> Result<(), Failure> {
        let vm = vm(dir);
        let run = match how {
            Down::Kill => run_lock::to_kill(&vm)?,
            Down::Stop | Down::Suspend => run_lock::to_stop(&vm),
        };
        if run.is_none() {
            return end_left(&vm, how);
        }
        crate::phone_control::control(&vm, how)
    }

    fn run(
        &self,
        home: PathBuf,
        rec: &Record,
        opts: Options,
        on_run: OnRun,
    ) -> Result<(), Failure> {
        Twins::new(home).run_emulator(rec.name.as_str(), &opts, on_run)
    }

    fn wait_ready(&self, twins: &Twins, rec: &Record, within: Duration) -> Result<(), Failure> {
        let ms = u64::try_from(within.as_millis()).unwrap_or(u64::MAX);
        twins.exec(rec.name.as_str(), &["true".to_owned()], None, Some(ms))?;
        Ok(())
    }
}
