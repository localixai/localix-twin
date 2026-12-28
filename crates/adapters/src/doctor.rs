//! `twin doctor` (docs/CONTRACT.md T70): what an update, a deleted file or a crash left wrong with
//! this Mac's twins, read from their files alone, and the one thing that mends each. What an OS
//! needs is looked at as `twin setup` does (T69).

use crate::engine::{Down, Up};
use crate::image_making::MARK;
use crate::run_version::{self, VERSION};
use crate::setup::{Asked, Tell};
use crate::simulator_set;
use crate::twins::Twins;
use crate::vm_store;
use std::path::Path;
use twin_core::code::{Code, Failure};
use twin_core::doctor::{Fix, Problem, is_older};
use twin_core::record::{EngineKind, Os, Record};

/// The kinds of problems, before the `:` of an id.
const OLDER: &str = "older";
const BROKEN: &str = "broken";
const UNREADY: &str = "unready";

/// What of the machine of `rec`, in `vm`, is not there.
fn gone(rec: &Record, vm: &Path) -> Option<&'static str> {
    let there: &[(&str, &'static str)] = match rec.engine {
        EngineKind::Attach => &[],
        EngineKind::Vz => &[
            (vm_store::VM_JSON, "its machine"),
            (vm_store::DISK, "its disk"),
        ],
        EngineKind::Emulator => &[("device.ini", "its device"), ("device.avd", "its device")],
        EngineKind::Simulator => &[
            (simulator_set::UDID, "its device"),
            (simulator_set::SET, "its device"),
        ],
    };
    there
        .iter()
        .find(|(file, _)| !vm.join(file).exists())
        .map(|(_, what)| *what)
}

/// What a person calls an OS.
const fn called(os: Os) -> &'static str {
    match os {
        Os::Macos => "macOS",
        Os::Linux => "Linux",
        Os::Android => "Android",
        Os::Ios => "iPhone",
    }
}

impl Twins {
    fn of_twin(&self, rec: &Record) -> Option<Problem> {
        let name = rec.name.as_str();
        let vm = self.store.dir(&rec.name).join("vm");
        let problem = |kind: &str, said: String, fix| Problem {
            id: format!("{kind}:{name}"),
            twin: Some(name.to_owned()),
            os: Some(rec.os),
            said,
            fix,
        };
        if let Some(what) = gone(rec, &vm) {
            let said = format!("{name} cannot start: {what} is gone; remove it and make it again");
            return Some(problem(BROKEN, said, None));
        }
        let run = vm_store::running(&vm)?;
        let ran = run_version::of(&vm, run.pid);
        is_older(ran.as_deref(), VERSION).then(|| {
            let by = ran.map_or_else(|| "an older twin".to_owned(), |v| format!("twin {v}"));
            let said = format!("{name} is still run by {by}, and this is {VERSION}");
            problem(OLDER, said, Some(Fix::Restart))
        })
    }

    /// The problem of a record that cannot be read: a later `twin`'s, or a spoiled one.
    fn unread(&self, name: &str, why: &str) -> Problem {
        let text = std::fs::read_to_string(self.store.twins().join(name).join("twin.json"));
        let newer = text
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v.get("version")?.as_u64())
            .is_some_and(|v| v > u64::from(twin_core::record::RECORD_VERSION));
        let (said, fix) = if newer {
            (
                format!("{name} was made by a newer twin"),
                Some(Fix::Update),
            )
        } else {
            (format!("{name} cannot be read: {why}"), None)
        };
        Problem {
            id: format!("{BROKEN}:{name}"),
            twin: Some(name.to_owned()),
            os: None,
            said,
            fix,
        }
    }

    /// What is wrong with this Mac's twins, by twin and then by OS.
    ///
    /// # Errors
    /// `engine` when the twins cannot be listed.
    pub fn doctor(&self) -> Result<Vec<Problem>, Failure> {
        let mut found = Vec::new();
        let mut oses = Vec::new();
        for rec in self.store.list()? {
            match rec {
                // One made on the way to an image is that image's making to mend.
                Ok(rec) if self.store.dir(&rec.name).join(MARK).is_file() => {}
                Ok(rec) => {
                    found.extend(self.of_twin(&rec));
                    if rec.engine != EngineKind::Attach && !oses.contains(&rec.os) {
                        oses.push(rec.os);
                    }
                }
                Err(broken) => found.push(self.unread(&broken.name, &broken.why)),
            }
        }
        for os in [Os::Linux, Os::Android, Os::Ios] {
            if oses.contains(&os) && !self.setup_state(os)?.ready() {
                found.push(Problem {
                    id: format!("{UNREADY}:{}", os.as_str()),
                    twin: None,
                    os: Some(os),
                    said: format!("what {} twins need is not all here", called(os)),
                    fix: Some(Fix::Setup),
                });
            }
        }
        // A system of the person's own SDK that went with its twins' devices: only they can bring it.
        for (name, system) in self.android_lost() {
            if found.iter().all(|p| p.id != format!("{UNREADY}:android")) {
                found.push(Problem {
                    id: format!("{BROKEN}:{name}"),
                    twin: Some(name.clone()),
                    os: Some(Os::Android),
                    said: format!("{name} cannot start: the Android it runs is gone ({system})"),
                    fix: None,
                });
            }
        }
        Ok(found)
    }

    /// Mends the problem `id` and answers what is left; one that is no more is mended already.
    /// `tell` hears a setup's state.
    ///
    /// # Errors
    /// `usage` for an id that names no problem, `unsupported` for one that `twin` does not mend, then
    /// the failure of what mends it.
    pub fn mend(
        &mut self,
        id: &str,
        asked: &Asked<'_>,
        tell: Tell<'_>,
    ) -> Result<Vec<Problem>, Failure> {
        let known = |(kind, _): &(&str, &str)| [OLDER, BROKEN, UNREADY].contains(kind);
        if id.split_once(':').filter(known).is_none() {
            return Err(Failure::usage(format!(
                "no problem is called {id:?}: `twin doctor` names those there are"
            )));
        }
        let Some(problem) = self.doctor()?.into_iter().find(|p| p.id == id) else {
            return self.doctor();
        };
        match (problem.fix, problem.twin, problem.os) {
            (Some(Fix::Restart), Some(name), _) => {
                self.down(&name, Down::Stop)?;
                self.up(&name, &Up::default())?;
            }
            (Some(Fix::Setup), _, Some(os)) => self.setup(os, asked, tell)?,
            (Some(Fix::Restart | Fix::Setup | Fix::Update) | None, _, _) => {
                return Err(Failure::new(
                    Code::Unsupported,
                    format!("{}: twin does not mend that", problem.said),
                ));
            }
        }
        self.doctor()
    }
}

#[cfg(test)]
#[path = "doctor_tests.rs"]
mod tests;
