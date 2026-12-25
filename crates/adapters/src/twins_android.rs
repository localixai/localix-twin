//! Android twins (docs/CONTRACT.md T60): one is made from an Android Virtual Device of this Mac
//! (the newest one, or the one named) or from another Android twin, cloned copy-on-write into
//! the twin's folder; its runner records the run's endpoints into the twin's record.

use crate::android_sdk::{self, DEVICE};
use crate::emulator_left;
use crate::twins::Twins;
use crate::vm_store;
use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;
use twin_core::bundle::RunRecord;
use twin_core::code::{Code, Failure};
use twin_core::name::TwinName;
use twin_core::record::{EngineKind, Os, Record};
use twin_core::url::{AgentUrl, ScreenUrl};

/// The screen of a twin that has not run yet.
const NOT_YET: &str = "vnc://127.0.0.1:1";

impl Twins {
    /// Whether `from` names an Android twin.
    #[must_use]
    pub fn is_android_twin(&self, from: &str) -> bool {
        TwinName::parse(from).is_ok_and(|n| {
            self.store
                .dir(&n)
                .join("vm")
                .join(format!("{DEVICE}.ini"))
                .is_file()
        })
    }

    /// The device a twin is made from when none is named: the most recently changed one.
    fn newest_avd() -> Result<String, Failure> {
        let home = android_sdk::avd_home();
        android_sdk::avds()
            .into_iter()
            .max_by_key(|n| {
                fs::metadata(home.join(format!("{n}.ini")))
                    .and_then(|m| m.modified())
                    .unwrap_or(SystemTime::UNIX_EPOCH)
            })
            .ok_or_else(|| {
                Failure::new(
                    Code::NotFound,
                    format!(
                        "no Android Virtual Device in {}: make one in Android Studio's Device Manager",
                        home.display()
                    ),
                )
            })
    }

    /// Makes Android twin `name` from device or Android twin `from` (the newest device when
    /// none); answers it and what it was made from.
    ///
    /// # Errors
    /// `not_found` for no SDK or no such device, `exists`, `engine` while the twin `from` runs or
    /// when cloning fails.
    pub fn create_android(
        &self,
        name: &str,
        from: Option<&str>,
    ) -> Result<(Record, String), Failure> {
        android_sdk::sdk()?;
        let name = TwinName::parse(name)?;
        let from = match from {
            Some(f) => f.to_owned(),
            None => Self::newest_avd()?,
        };
        let (home, device): (PathBuf, &str) = if self.is_android_twin(&from) {
            let twin = TwinName::parse(&from)?;
            let vm = self.store.dir(&twin).join("vm");
            // Its emulator writes the disks while they would be copied, one after another; it does
            // so from its start on, before the run's record is there.
            if vm_store::held(&vm) || emulator_left::runs(&vm)? {
                return Err(Failure::new(
                    Code::Engine,
                    format!("{from} is running: stop it to clone it"),
                ));
            }
            (vm, DEVICE)
        } else {
            (android_sdk::avd_home(), from.as_str())
        };
        let rec = Record {
            name,
            engine: EngineKind::Emulator,
            os: Os::Android,
            screen: ScreenUrl::parse(NOT_YET)?,
            agent: None,
        };
        self.store.create(&rec)?;
        let vm = self.store.dir(&rec.name).join("vm");
        let made = android_sdk::clone_avd(&home, device, &vm).and_then(|()| {
            fs::write(vm.join(vm_store::ORIGIN), format!("{from}\n"))
                .map_err(|e| Failure::new(Code::Engine, format!("cannot write the origin: {e}")))
        });
        if let Err(e) = made {
            let _ = fs::remove_dir_all(self.store.dir(&rec.name));
            return Err(e);
        }
        Ok((rec, from))
    }

    /// Runs Android twin `name` until its emulator exits (`twin run`); once it runs, its record
    /// gets this run's endpoints and `ready` hears them.
    ///
    /// # Errors
    /// `not_found`, `unsupported` for another engine, or the runner's failure.
    pub fn run_emulator(
        &self,
        name: &str,
        opts: &crate::vz_runner::Options,
        ready: impl FnOnce(&RunRecord) -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        let r = self.record(name)?;
        if r.engine != EngineKind::Emulator {
            return Err(Failure::new(
                Code::Unsupported,
                format!("{name} is not an Android twin"),
            ));
        }
        let vm = self.store.dir(&r.name).join("vm");
        crate::emulator_runner::run(&vm, opts, |run| {
            let rec = Record {
                screen: ScreenUrl::parse(&run.screen)?,
                agent: Some(AgentUrl::parse(&run.agent)?),
                ..r.clone()
            };
            self.store.save(&rec)?;
            ready(run)
        })
    }
}
