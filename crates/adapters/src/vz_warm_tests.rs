//! Tests of the warm start's files: who may take the image's saved machine, and under which
//! network address the twin then runs. The machines here are files alone; none is started.

use super::{before_start, is_warm, keep, offer, own_address};
use crate::run_lock::RunLock;
use crate::vm_store::{self, STATE};
use std::fs;
use std::path::{Path, PathBuf};
use twin_core::bundle::{Bundle, RunRecord, Size};

const WARM_MAC: &str = "02:00:00:00:00:aa";

struct Home(PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Home {
    /// A home with the image `img`, warm.
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("twin-warm-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let home = Self(root);
        fs::create_dir_all(home.twins()).unwrap();
        machine(&home.image(), "02:00:00:00:00:01", "cold");
        let saved = home.0.join("saved");
        machine(&saved, WARM_MAC, "warm");
        fs::write(saved.join(STATE), "state").unwrap();
        fs::write(saved.join("capture-approved"), "").unwrap();
        keep(&home.image(), &saved).unwrap();
        home
    }
    fn image(&self) -> PathBuf {
        self.0.join("images/img")
    }
    fn twins(&self) -> PathBuf {
        self.0.join("twins")
    }
    /// A new twin of the image, its bundle's folder.
    fn twin(&self, name: &str, size: Size) -> PathBuf {
        let vm = self.twins().join(name).join("vm");
        fs::create_dir_all(vm.parent().unwrap()).unwrap();
        let made = vm_store::clone(&self.image(), &vm, size).unwrap();
        offer(&self.image(), &vm, &made).unwrap();
        vm
    }
}

fn machine(dir: &Path, mac: &str, disk: &str) {
    fs::create_dir_all(dir).unwrap();
    let b = Bundle::for_install(
        "aHc=".into(),
        "aWQ=".into(),
        mac.into(),
        (4, 4096, None),
        (1, 1),
    );
    fs::write(dir.join("vm.json"), b.to_json()).unwrap();
    fs::write(dir.join("disk.img"), disk).unwrap();
    fs::write(dir.join("aux.img"), disk).unwrap();
}

/// Runs the machine in `vm`, as far as others can tell, while what it returns lives.
fn run(vm: &Path) -> RunLock {
    let hold = RunLock::take(vm).unwrap();
    let rec = RunRecord {
        pid: i32::try_from(std::process::id()).unwrap(),
        screen: "vnc://127.0.0.1:1".into(),
        agent: "unix:/none".into(),
        suspendable: true,
    };
    vm_store::write_run(vm, &rec).unwrap();
    hold
}

fn disk(vm: &Path) -> String {
    fs::read_to_string(vm.join("disk.img")).unwrap()
}

fn mac(vm: &Path) -> String {
    vm_store::read(vm).unwrap().mac
}

#[test]
fn a_new_twin_takes_the_warm_machine_and_its_own_address_back_at_a_boot() {
    let h = Home::new("takes");
    assert!(is_warm(&h.image()));
    let vm = h.twin("a", Size::default());
    let own = mac(&vm);
    drop(before_start(&h.twins(), &vm, true).unwrap());
    assert_eq!((disk(&vm).as_str(), mac(&vm).as_str()), ("warm", WARM_MAC));
    assert!(vm.join(STATE).is_file() && vm.join("capture-approved").is_file());
    own_address(&vm).unwrap();
    assert_eq!(mac(&vm), own);
    // The image's saved machine stays for the next twin.
    assert!(is_warm(&h.image()));
}

#[test]
fn a_second_twin_boots_while_the_warm_address_is_in_use() {
    let h = Home::new("second");
    let a = h.twin("a", Size::default());
    drop(before_start(&h.twins(), &a, true).unwrap());
    let _running = run(&a);
    let b = h.twin("b", Size::default());
    let own = mac(&b);
    drop(before_start(&h.twins(), &b, true).unwrap());
    assert_eq!((disk(&b), mac(&b)), ("cold".into(), own));
    assert!(!b.join(STATE).exists());
}

#[test]
fn a_saved_twin_does_not_resume_on_an_address_in_use() {
    let h = Home::new("saved");
    let (a, b) = (h.twin("a", Size::default()), h.twin("b", Size::default()));
    drop(before_start(&h.twins(), &a, true).unwrap());
    drop(before_start(&h.twins(), &b, true).unwrap());
    let _running = run(&a);
    let refused = before_start(&h.twins(), &b, true).unwrap_err();
    assert!(
        refused.message.contains("a runs with"),
        "{}",
        refused.message
    );
    assert!(b.join(STATE).is_file(), "the saved machine is kept");
}

#[test]
fn only_a_first_plain_start_at_the_images_size_is_warm() {
    let h = Home::new("only");
    let shared = h.twin("shared", Size::default());
    drop(before_start(&h.twins(), &shared, false).unwrap());
    drop(before_start(&h.twins(), &shared, true).unwrap());
    let bigger = Size {
        cpus: Some(6),
        ..Size::default()
    };
    let big = h.twin("big", bigger);
    drop(before_start(&h.twins(), &big, true).unwrap());
    let gone = h.twin("gone", Size::default());
    fs::remove_dir_all(h.image()).unwrap();
    drop(before_start(&h.twins(), &gone, true).unwrap());
    for vm in [shared, big, gone] {
        assert_eq!(disk(&vm), "cold", "{}", vm.display());
        assert!(!vm.join(STATE).exists());
    }
}
