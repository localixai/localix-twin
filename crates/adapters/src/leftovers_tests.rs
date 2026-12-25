//! What an install that runs now writes is not a leftover, whether it takes locks or, as a `twin`
//! up to 0.2.3, none.
use super::{Pruned, names};
use crate::image_making::Hold;
use crate::twins::Twins;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// A home with a cut install's folder and a cut download, both written long ago.
struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let home = Self(std::env::temp_dir().join(format!("twin-{name}-{}", std::process::id())));
        fs::create_dir_all(home.growing()).unwrap();
        fs::create_dir_all(home.0.join("cache/ipsw")).unwrap();
        fs::write(home.growing().join("disk.img"), "half").unwrap();
        fs::write(home.part(), "half").unwrap();
        for path in [home.growing().join("disk.img"), home.growing(), home.part()] {
            age(&path);
        }
        home
    }
    fn growing(&self) -> PathBuf {
        self.0.join("images/.installing-tahoe")
    }
    fn part(&self) -> PathBuf {
        self.0.join("cache/ipsw/25B2.ipsw.part")
    }
    fn prune(&self) -> Pruned {
        Twins::new(self.0.clone()).prune(true).unwrap()
    }
    /// Asserts that nothing goes now, as both are in use.
    fn all_stays(&self) {
        let found = self.prune();
        assert_eq!(found.leftovers, Vec::new());
        assert_eq!(found.in_use, [self.part(), self.growing()]);
        assert!(self.part().is_file() && self.growing().join("disk.img").is_file());
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn age(path: &Path) {
    let long_ago = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    File::open(path).unwrap().set_modified(long_ago).unwrap();
}

#[test]
fn what_a_running_install_holds_is_left_alone() {
    let home = Home::new("prune-held");
    let making = Hold::try_take(&home.0.join("images"), ".lock-tahoe").unwrap();
    let downloading = Hold::try_take(&home.0.join("cache/ipsw"), ".lock").unwrap();
    home.all_stays();
    drop((making, downloading));
    let found = home.prune();
    assert_eq!((found.leftovers.len(), found.in_use.len()), (2, 0));
    assert!(!home.part().exists() && !home.growing().exists());
}

#[test]
fn what_a_program_has_open_without_a_lock_is_left_alone() {
    let home = Home::new("prune-open");
    let open = [home.part(), home.growing().join("disk.img")].map(|f| File::open(f).unwrap());
    home.all_stays();
    drop(open);
    assert_eq!(home.prune().leftovers.len(), 2);
}

#[test]
fn what_was_just_written_is_left_alone() {
    let home = Home::new("prune-fresh");
    fs::write(home.part(), "more").unwrap();
    fs::write(home.growing().join("vm.json"), "{}").unwrap();
    home.all_stays();
}

#[test]
fn a_running_older_install_is_known_by_its_command() {
    let curl = "/usr/bin/curl --fail --location --retry 3 --continue-at - --output \
                /Users/a/.localix-twin/cache/ipsw/25B2.ipsw.part https://updates.example/x.ipsw";
    assert!(names(curl, "25B2.ipsw.part"));
    assert!(!names(curl, "25A1.ipsw.part"));
    let install = "/Users/a/.local/bin/twin image install tahoe --keep-ipsw";
    assert!(names(install, "25A1.ipsw"));
    assert!(!names(install, "25A1.ipsw.part"));
    assert!(!names("twin image list", "25A1.ipsw"));
    assert!(!names("vi notes on twin image install", "25A1.ipsw"));
}
