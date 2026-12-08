//! The `simulator` engine (docs/CONTRACT.md T61): a twin is an iOS Simulator device in its own
//! device set in `vm/` of the twin's folder. `up` starts a runner (`twin run <name>`,
//! `simulator_runner`) as its own process group, as `vz` does, and returns once the device has
//! booted and its screen answers; `down` asks the runner through its control socket, and the
//! device is shut down (an iOS twin keeps no running state). The state is whether a live runner
//! holds the device.

use crate::engine::{Down, Engine, OnRun, TwinState, Up};
use crate::twins::Twins;
use crate::vm_store;
use crate::vz_runner::Options;
use std::path::{Path, PathBuf};
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_core::record::{EngineKind, Record};

/// The `simulator` engine.
pub struct Simulator;

fn vm(dir: &Path) -> PathBuf {
    dir.join("vm")
}

impl Engine for Simulator {
    fn kind(&self) -> EngineKind {
        EngineKind::Simulator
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
                "an iOS twin shares no folders",
            ));
        }
        if vm_store::running(&vm(dir)).is_some() {
            return Ok(());
        }
        crate::vz_engine::start_runner(rec, &vm(dir), how)
    }

    fn down(&self, _: &Record, dir: &Path, how: Down) -> Result<(), Failure> {
        if how == Down::Suspend {
            return Err(Failure::new(
                Code::Unsupported,
                "an iOS twin keeps no running state: `twin down` without --suspend stops it",
            ));
        }
        if vm_store::running(&vm(dir)).is_none() {
            crate::simulator_set::shutdown_all(&vm(dir));
            return Ok(());
        }
        crate::emulator_runner::control(&vm(dir), how)
    }

    fn run(&self, home: PathBuf, rec: &Record, _: Options, on_run: OnRun) -> Result<(), Failure> {
        Twins::new(home).run_simulator(rec.name.as_str(), on_run)
    }

    fn wait_ready(&self, _: &Twins, _: &Record, _: Duration) -> Result<(), Failure> {
        Ok(())
    }
}
