//! The QEMU command lines, against golden files of one argument a line.

use super::{Machine, Paths, Phase, Ports, Start, argv};
use crate::code::Code;
use crate::qmp_wire::SavedState;

fn machine() -> Machine {
    Machine {
        cpus: 4,
        memory_mib: 6144,
        display: (2560, 1600),
        mac: "02:00:00:00:00:01".into(),
    }
}

/// Paths of a twin whose folder has a comma in its name, which QEMU reads doubled.
fn paths() -> Paths {
    Paths {
        firmware: "/opt/homebrew/share/qemu/edk2-aarch64-code.fd".into(),
        vars: "/h/twins/w,1/vars.fd".into(),
        disk: "/h/twins/w,1/disk.qcow2".into(),
        qmp: "/tmp/tw/monitor.sock".into(),
        ready: "/tmp/tw/ready.sock".into(),
    }
}

fn lines(golden: &str) -> Vec<String> {
    golden.lines().map(str::to_owned).collect()
}

fn ports() -> Ports {
    Ports::new(5903, 52011).unwrap()
}

#[test]
fn a_run_from_the_saved_ready_state_matches_its_golden_file() {
    let args = argv(
        &machine(),
        &paths(),
        &ports(),
        &Phase::Run(Start::Saved(SavedState::Ready)),
    );
    assert_eq!(
        args,
        Ok(lines(include_str!("../tests/golden/qemu-run-ready.txt")))
    );
}

#[test]
fn setup_matches_its_golden_file() {
    let medium = "/h/cache/windows/medium.img".to_owned();
    let args = argv(&machine(), &paths(), &ports(), &Phase::Setup { medium });
    assert_eq!(
        args,
        Ok(lines(include_str!("../tests/golden/qemu-setup.txt")))
    );
}

#[test]
fn a_cold_run_loads_no_state_and_the_same_machine_otherwise() {
    let cold = argv(&machine(), &paths(), &ports(), &Phase::Run(Start::Cold)).unwrap_or_default();
    let mut ready = lines(include_str!("../tests/golden/qemu-run-ready.txt"));
    ready.truncate(ready.len() - 2);
    assert_eq!(cold, ready);
    let suspended = argv(
        &machine(),
        &paths(),
        &ports(),
        &Phase::Run(Start::Saved(SavedState::Suspend)),
    );
    assert!(suspended.is_ok_and(|a| a.ends_with(&["-loadvm".to_owned(), "suspend".to_owned()])));
}

#[test]
fn never_nvme_and_the_disk_gives_freed_blocks_back() {
    let all = argv(&machine(), &paths(), &ports(), &Phase::Run(Start::Cold))
        .unwrap_or_default()
        .join(" ");
    assert!(!all.contains("nvme"));
    assert!(all.contains("virtio-blk-pci") && all.contains("discard=unmap,detect-zeroes=unmap"));
}

#[test]
fn a_relative_path_a_zero_size_or_a_bad_mac_is_engine() {
    let mut p = paths();
    p.disk = "disk.qcow2".into();
    assert_eq!(
        argv(&machine(), &p, &ports(), &Phase::Run(Start::Cold)).map_err(|e| e.code),
        Err(Code::Engine)
    );
    let mut m = machine();
    m.display = (0, 1600);
    assert_eq!(
        argv(&m, &paths(), &ports(), &Phase::Run(Start::Cold)).map_err(|e| e.code),
        Err(Code::Engine)
    );
    let mut m = machine();
    m.mac = "02:00:00:00:00:01,id=x".into();
    assert_eq!(
        argv(&m, &paths(), &ports(), &Phase::Run(Start::Cold)).map_err(|e| e.code),
        Err(Code::Engine)
    );
    let mut m = machine();
    m.cpus = 0;
    assert_eq!(
        argv(&m, &paths(), &ports(), &Phase::Run(Start::Cold)).map_err(|e| e.code),
        Err(Code::Engine)
    );
}

#[test]
fn the_screen_is_a_vnc_port_from_5900_up() {
    assert_eq!(Ports::new(5899, 1).map_err(|e| e.code), Err(Code::Engine));
    assert_eq!(Ports::new(5900, 0).map_err(|e| e.code), Err(Code::Engine));
    assert!(Ports::new(5900, 2222).is_ok());
}
