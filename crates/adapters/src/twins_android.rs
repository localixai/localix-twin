//! Android twins (docs/CONTRACT.md T60): one is made from an Android Virtual Device of this Mac (the
//! newest one, the one named, or the one twin brought, T69) or from another Android twin, cloned copy-on-write into
//! the twin's folder; its runner records the run's endpoints into the twin's record.

use crate::android_own::AndroidOwn;
use crate::android_sdk::{self, DEVICE};
use crate::emulator_left;
use crate::twins::Twins;
use crate::vm_store;
use std::fs;
use std::path::PathBuf;
use twin_core::android_packages::PHONE;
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

    /// Makes Android twin `name` from device or Android twin `from`: when none, the person's newest
    /// device, else the one twin brought (T69); answers it and what it was made from.
    ///
    /// # Errors
    /// `not_found` where Android is not set up or for no such device, `exists`, `engine` while the twin `from` runs or
    /// when cloning fails.
    pub fn create_android(
        &self,
        name: &str,
        from: Option<&str>,
    ) -> Result<(Record, String), Failure> {
        let name = TwinName::parse(name)?;
        let persons = android_sdk::persons_device();
        let own = AndroidOwn::new(self.store.home());
        if persons.is_none() && !own.is_ready() {
            return Err(android_sdk::not_set_up());
        }
        let from = from
            .map(str::to_owned)
            .or(persons)
            .unwrap_or_else(|| PHONE.to_owned());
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
        } else if from == PHONE && own.has_phone() && !android_sdk::avds().contains(&from) {
            (android_sdk::own_avds(self.store.home()), PHONE)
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
