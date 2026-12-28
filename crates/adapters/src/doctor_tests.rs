//! Tests of what is found wrong with twins, on records and files alone.

use crate::run_version;
use crate::setup::Asked;
use crate::twins::Twins;
use crate::twins_linux::LinuxInstall;
use crate::vm_store;
use std::fs;
use std::path::PathBuf;
use twin_core::bundle::{Bundle, RunRecord};
use twin_core::code::Code;
use twin_core::doctor::{Fix, Problem};
use twin_core::name::TwinName;
use twin_core::record::{EngineKind, Os, Record};
use twin_core::url::ScreenUrl;

struct Home(PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Home {
    fn new(name: &str) -> Self {
        let home = std::env::temp_dir().join(format!("twin-doctor-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        Self(home)
    }
    fn twins(&self) -> Twins {
        Twins::new(self.0.clone())
    }
    /// A Linux machine at `at`, whose disk is empty.
    fn machine(&self, at: &str) -> PathBuf {
        let dir = self.0.join(at);
        fs::create_dir_all(&dir).unwrap();
        let bundle = Bundle::for_linux("02:00:00:00:00:01".to_owned(), 4, 4096, None);
        fs::write(dir.join(vm_store::VM_JSON), bundle.to_json()).unwrap();
        fs::write(dir.join(vm_store::DISK), "").unwrap();
        dir
    }
    fn twin(&self, name: &str) -> PathBuf {
        let rec = Record {
            name: TwinName::parse(name).unwrap(),
            engine: EngineKind::Vz,
            os: Os::Linux,
            screen: ScreenUrl::parse("vnc://127.0.0.1:1").unwrap(),
            agent: None,
        };
        self.twins().store.create(&rec).unwrap();
        self.machine(&format!("twins/{name}/vm"))
    }
    fn found(&self) -> Vec<(String, Option<Fix>)> {
        let all = self.twins().doctor().unwrap();
        all.into_iter().map(|p: Problem| (p.id, p.fix)).collect()
    }
}

#[test]
fn a_whole_twin_has_nothing_wrong_and_a_lost_disk_is_found() {
    let home = Home::new("whole");
    assert_eq!(home.found(), []);
    home.machine("images/ubuntu");
    let vm = home.twin("box");
    assert_eq!(home.found(), []);
    fs::remove_file(vm.join(vm_store::DISK)).unwrap();
    assert_eq!(home.found(), [("broken:box".to_owned(), None)]);
}

#[test]
fn an_os_that_has_twins_and_lost_what_they_come_from_is_set_up_again() {
    let home = Home::new("unready");
    home.twin("box");
    let unready = ("unready:linux".to_owned(), Some(Fix::Setup));
    assert_eq!(home.found(), [unready]);
}

#[test]
fn a_machine_an_older_twin_runs_is_told_by_what_its_runner_wrote() {
    let home = Home::new("older");
    home.machine("images/ubuntu");
    let vm = home.twin("box");
    let run = RunRecord {
        pid: i32::try_from(std::process::id()).unwrap(),
        screen: "vnc://127.0.0.1:1".into(),
        agent: "unix:/none".into(),
        suspendable: false,
    };
    let _runs = crate::run_lock::RunLock::take(&vm).unwrap();
    vm_store::write_run(&vm, &run).unwrap();
    assert_eq!(home.found(), []);
    let older = [("older:box".to_owned(), Some(Fix::Restart))];
    // Another runner's word is none, and neither is no word at all.
    fs::write(vm.join("run.version"), "1 99.0.0\n").unwrap();
    assert_eq!(home.found(), older);
    fs::write(vm.join("run.version"), format!("{} 0.2.0\n", run.pid)).unwrap();
    assert_eq!(home.found(), older);
    let said = &home.twins().doctor().unwrap()[0].said;
    assert!(said.contains("twin 0.2.0"), "{said}");
    run_version::note(&vm, run.pid);
    assert_eq!(home.found(), []);
}

#[test]
fn a_record_of_a_later_twin_asks_for_an_update_and_a_spoiled_one_for_nothing() {
    let home = Home::new("record");
    for (name, text) in [("late", r#"{"version":2}"#), ("spoiled", "{")] {
        let dir = home.0.join("twins").join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("twin.json"), text).unwrap();
    }
    let expected = [
        ("broken:late".to_owned(), Some(Fix::Update)),
        ("broken:spoiled".to_owned(), None),
    ];
    assert_eq!(home.found(), expected);
}

#[test]
fn only_a_problem_that_has_a_fix_is_mended() {
    let home = Home::new("mend");
    let vm = home.twin("box");
    home.machine("images/ubuntu");
    fs::remove_file(vm.join(vm_store::DISK)).unwrap();
    let linux = LinuxInstall::standard(None);
    let asked = Asked {
        accept: false,
        linux: &linux,
    };
    let mut twins = home.twins();
    let mut mend = |id: &str| twins.mend(id, &asked, &mut |_| {});
    assert_eq!(mend("box").unwrap_err().code, Code::Usage);
    assert_eq!(mend("broken:box").unwrap_err().code, Code::Unsupported);
    // Mended by somebody else meanwhile.
    assert_eq!(mend("unready:linux").unwrap().len(), 1);
}
