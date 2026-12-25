//! Tests of who makes an image, and of what a cut making leaves. The machines are files alone.

use super::{MARK, Step};
use crate::image_bare::Asked;
use crate::twins::Twins;
use crate::vm_store::{self, AUX, DISK};
use crate::vz_runner::spawn;
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::time::Duration;
use twin_core::bundle::{Bundle, Size};
use twin_core::code::Code;
use twin_core::record::Os;

struct Home(PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Home {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("twin-making-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        Self(root)
    }
    fn twins(&self) -> Twins {
        Twins::new(self.0.clone())
    }
    fn image(&self, name: &str) -> PathBuf {
        let dir = self.0.join("images").join(name);
        fs::create_dir_all(&dir).unwrap();
        let mac = "02:00:00:00:00:01".to_owned();
        let b = Bundle::for_linux(mac, 4, 4096, None);
        for f in [DISK, AUX] {
            fs::write(dir.join(f), "").unwrap();
        }
        fs::write(dir.join(vm_store::VM_JSON), b.to_json()).unwrap();
        dir
    }
    fn has_twin(&self, name: &str) -> bool {
        self.0.join("twins").join(name).exists()
    }
}

fn quiet(_: &str) {}

#[test]
fn what_a_cut_making_left_goes_at_the_next_one() {
    let home = Home::new("cut");
    let mut t = home.twins();
    let from = home.image("ubuntu-bare");
    drop(t.making("ubuntu", &mut quiet).unwrap());
    for step in [Step::Prepare, Step::Warm] {
        t.create_work(("ubuntu", step), "ubuntu-bare", Size::default())
            .unwrap();
    }
    let growing = home.image(".installing-ubuntu");
    let mut said = Vec::new();
    let hold = t
        .making("ubuntu", &mut |l| said.push(l.to_owned()))
        .unwrap();
    assert!(!home.has_twin("ubuntu-prepare") && !home.has_twin("ubuntu-warm"));
    assert!(!growing.exists());
    assert!(from.exists(), "the source stays");
    assert_eq!(said.len(), 3, "{said:?}");
    t.create_work(("ubuntu", Step::Prepare), "ubuntu-bare", Size::default())
        .unwrap();
    drop(hold);
}

#[test]
fn another_images_leftovers_go_too_but_not_while_it_is_made() {
    let home = Home::new("others");
    let mut t = home.twins();
    home.image("ubuntu-bare");
    let making = t.making("ubuntu", &mut quiet).unwrap();
    t.create_work(("ubuntu", Step::Prepare), "ubuntu-bare", Size::default())
        .unwrap();
    drop(t.making("other", &mut quiet).unwrap());
    assert!(home.has_twin("ubuntu-prepare"), "it is being made");
    drop(making);
    drop(t.making("other", &mut quiet).unwrap());
    assert!(!home.has_twin("ubuntu-prepare"));
}

#[test]
fn a_persons_twin_of_the_works_name_stays_and_is_named() {
    let home = Home::new("person");
    let mut t = home.twins();
    home.image("ubuntu-bare");
    t.create("ubuntu-prepare", "ubuntu-bare", Size::default())
        .unwrap();
    let _hold = t.making("ubuntu", &mut quiet).unwrap();
    let e = t
        .create_work(("ubuntu", Step::Prepare), "ubuntu-bare", Size::default())
        .unwrap_err();
    assert_eq!(e.code, Code::Exists);
    assert!(
        e.message.contains("twin rm ubuntu-prepare"),
        "{}",
        e.message
    );
    assert!(home.has_twin("ubuntu-prepare"));
}

#[test]
fn a_bare_image_goes_once_the_ready_one_is_there_unless_it_is_a_persons() {
    let home = Home::new("bare");
    let mut t = home.twins();
    let ours = home.image("a-bare");
    fs::write(ours.join(MARK), "").unwrap();
    drop(t.making("a", &mut quiet).unwrap());
    assert!(ours.exists(), "there is no ready one to have instead");
    home.image("a");
    assert_eq!(
        t.making_new("a", &mut quiet).unwrap_err().code,
        Code::Exists
    );
    assert!(!ours.exists(), "cut after the ready one was in place");
    let person = home.image("b-bare");
    assert!(
        t.bare_left("b", Os::Linux, Asked::default(), &mut quiet)
            .unwrap()
            .is_some()
    );
    assert_eq!(
        t.bare_left("b", Os::Macos, Asked::default(), &mut quiet)
            .unwrap_err()
            .code,
        Code::Exists
    );
    t.end_bare("b", Ok(()), &mut quiet).unwrap();
    assert!(person.exists());
}

#[test]
fn an_image_still_being_made_is_no_image_yet() {
    let home = Home::new("hidden");
    let t = home.twins();
    home.image(".installing-ubuntu");
    assert_eq!(t.images(), Vec::new());
    assert_eq!(t.default_image(Os::Linux), None);
}

#[test]
fn a_second_making_waits_for_the_first() {
    let home = Home::new("wait");
    let first = home.twins().making("ubuntu", &mut quiet).unwrap();
    let (tx, rx) = channel();
    let (said, heard) = channel();
    let mut second = home.twins();
    spawn("second", move || {
        let hold = second.making("ubuntu", &mut |l| said.send(l.to_owned()).unwrap());
        let _ = tx.send(hold.map(drop));
    })
    .unwrap();
    let line = heard.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(line.contains("waiting"), "{line}");
    assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
    drop(first);
    rx.recv_timeout(Duration::from_secs(10)).unwrap().unwrap();
}
