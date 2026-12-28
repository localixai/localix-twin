//! iOS twins (docs/CONTRACT.md T61): one is a new iOS Simulator device of the device type named
//! (`--from "iPhone 18 Pro"`), or by default the iPhone Pro with the highest number, on the newest
//! iOS runtime of this Mac's Xcode, in a device set of its own; its runner records the run's
//! screen into the twin's record. An iOS twin runs no agent.

use crate::simulator_set;
use crate::twins::Twins;
use crate::vm_store;
use crate::xcode;
use std::fs;
use twin_core::bundle::RunRecord;
use twin_core::code::{Code, Failure};
use twin_core::name::TwinName;
use twin_core::record::{EngineKind, Os, Record};
use twin_core::url::ScreenUrl;

/// The screen of a twin that has not run yet.
const NOT_YET: &str = "vnc://127.0.0.1:1";

impl Twins {
    /// Makes iOS twin `name` of device type `from` (the default when none); answers it and the
    /// device type it was made as.
    ///
    /// # Errors
    /// `not_found` for no Xcode, no iOS runtime or no such device type, `exists`, `engine` when
    /// the device cannot be made.
    pub fn create_ios(&self, name: &str, from: Option<&str>) -> Result<(Record, String), Failure> {
        let developer = xcode::developer()?;
        let name = TwinName::parse(name)?;
        let pick = simulator_set::pick(&developer, from)?;
        let rec = Record {
            name,
            engine: EngineKind::Simulator,
            os: Os::Ios,
            screen: ScreenUrl::parse(NOT_YET)?,
            agent: None,
        };
        self.store.create(&rec)?;
        let vm = self.store.dir(&rec.name).join("vm");
        let made = simulator_set::create(&developer, &vm, &pick).and_then(|_| {
            fs::write(vm.join(vm_store::ORIGIN), format!("{}\n", pick.name))
                .map_err(|e| Failure::new(Code::Engine, format!("cannot write the origin: {e}")))
        });
        if let Err(e) = made {
            let _ = fs::remove_dir_all(self.store.dir(&rec.name));
            return Err(e);
        }
        Ok((rec, pick.name))
    }

    /// Runs iOS twin `name` until `down` (`twin run`); once it runs, its record gets this run's
    /// screen and `ready` hears it.
    ///
    /// # Errors
    /// `not_found`, `unsupported` for another engine, or the runner's failure.
    pub fn run_simulator(
        &self,
        name: &str,
        ready: impl FnOnce(&RunRecord) -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        let r = self.record(name)?;
        if r.engine != EngineKind::Simulator {
            return Err(Failure::new(
                Code::Unsupported,
                format!("{name} is not an iOS twin"),
            ));
        }
        let vm = self.store.dir(&r.name).join("vm");
        crate::simulator_runner::run(&vm, |run| {
            let rec = Record {
                screen: ScreenUrl::parse(&run.screen)?,
                ..r.clone()
            };
            self.store.save(&rec)?;
            ready(run)
        })
    }
}
