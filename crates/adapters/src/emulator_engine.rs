//! The `emulator` engine (docs/CONTRACT.md T60): a twin is an Android Virtual Device of this Mac,
//! its own copy-on-write clone in `vm/` of the twin's folder, run by the SDK's emulator. `up`
//! starts a runner (`twin run <name>`, `emulator_runner`) as its own process group, as `vz` does,
//! and returns once the device has booted and its screen and agent answer. `down` asks the runner
//! through its control socket. The state is whether a live runner holds the device.

use crate::engine::{Down, Engine, OnRun, TwinState, Up};
use crate::twins::Twins;
use crate::vm_store;
use crate::vz_runner::Options;
use std::path::{Path, PathBuf};
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_core::record::{EngineKind, Record};

/// The `emulator` engine.
pub struct Emulator;

fn vm(dir: &Path) -> PathBuf {
    dir.join("vm")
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
        if vm_store::running(&vm(dir)).is_some() {
            return Ok(());
        }
        crate::vz_engine::start_runner(rec, &vm(dir), how)
    }

    fn down(&self, _: &Record, dir: &Path, how: Down) -> Result<(), Failure> {
        if vm_store::running(&vm(dir)).is_none() {
            return Ok(());
        }
        crate::emulator_runner::control(&vm(dir), how)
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
