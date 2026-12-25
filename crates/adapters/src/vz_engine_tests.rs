//! What the `vz` engine refuses to stop, says of an approval, and starts its runner with.

use super::{APPROVED, Duration, LOG, Up, Vz, note_approval, now, runner_args};
use crate::engine::{Down, Engine as _};
use crate::vm_store;
use twin_core::bundle::{Bundle, RunRecord};
use twin_core::code::{Code, Failure};
use twin_core::name::TwinName;
use twin_core::record::{EngineKind, Os, Record};
use twin_core::url::ScreenUrl;

#[test]
fn a_run_whose_state_cannot_be_saved_is_not_asked_to_suspend() {
    let dir = std::env::temp_dir().join(format!("twin-shared-{}", std::process::id()));
    let vm = dir.join("vm");
    std::fs::create_dir_all(&vm).unwrap();
    let size = ((4, 4096, None), (1, 1));
    let mac = "02:00:00:00:00:01".to_owned();
    let bundle = Bundle::for_install("aHc=".into(), "aWQ=".into(), mac, size.0, size.1);
    std::fs::write(vm.join(vm_store::VM_JSON), bundle.to_json()).unwrap();
    let screen = "vnc://127.0.0.1:1";
    let run = RunRecord {
        pid: i32::try_from(std::process::id()).unwrap(),
        screen: screen.into(),
        agent: "unix:/none".into(),
        suspendable: false,
    };
    let mut running = crate::run_lock::RunLock::take(&vm).unwrap();
    vm_store::write_run(&vm, &run).unwrap();
    let rec = Record {
        name: TwinName::parse("box").unwrap(),
        engine: EngineKind::Vz,
        os: Os::Macos,
        screen: ScreenUrl::parse(screen).unwrap(),
        agent: None,
    };
    let refused = Vz.down(&rec, &dir, Down::Suspend).unwrap_err();
    assert_eq!(refused.code, Code::Unsupported, "{}", refused.message);
    // Asked while it still starts: its record comes only later.
    std::fs::remove_file(vm.join(vm_store::RUN_JSON)).unwrap();
    let starting = std::thread::Builder::new().spawn(move || {
        crate::clock::sleep_until(now() + Duration::from_millis(300));
        vm_store::write_run(&vm, &run).unwrap();
        running.started();
        running
    });
    let refused = Vz.down(&rec, &dir, Down::Suspend).unwrap_err();
    assert_eq!(refused.code, Code::Unsupported, "{}", refused.message);
    drop(starting.unwrap().join().unwrap());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_disk_that_refuses_the_approval_is_said_and_does_not_stop_the_start() {
    let vm = std::env::temp_dir().join(format!("twin-approval-{}", std::process::id()));
    std::fs::create_dir_all(&vm).unwrap();
    note_approval(&vm, Err(Failure::new(Code::Engine, "a link"))).unwrap();
    assert!(!vm.join(APPROVED).exists(), "it is not approved");
    let log = std::fs::read_to_string(vm.join(LOG)).unwrap();
    assert_eq!(log, "the agent's captures are not approved: a link\n");
    note_approval(&vm, Ok(())).unwrap();
    assert!(vm.join(APPROVED).exists());
    std::fs::remove_dir_all(vm).unwrap();
}

#[test]
fn every_shared_folder_reaches_the_runner_in_one_flag() {
    let how = Up {
        fresh: true,
        shares: vec!["a=/a".into(), "b=/b:ro".into()],
    };
    let want = ["run", "box", "--json", "--fresh", "--share", "a=/a,b=/b:ro"];
    assert_eq!(runner_args("box", &how), want);
    assert_eq!(runner_args("box", &Up::default()), ["run", "box", "--json"]);
}
