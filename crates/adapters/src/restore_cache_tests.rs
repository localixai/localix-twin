//! Tests of the restore images in the cache: what goes and what stays. Downloads are of local files.

use super::{WHOLE, beside, fetch, is_ours};
use std::fs;
use std::path::PathBuf;

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Dir {
    /// A cache folder, and beside it what is downloaded.
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("twin-ipsw-{name}-{}", std::process::id()));
        fs::create_dir_all(root.join("ipsw")).unwrap();
        fs::write(root.join("apple"), "an image").unwrap();
        Self(root)
    }
    fn cache(&self) -> PathBuf {
        self.0.join("ipsw")
    }
    fn url(&self) -> String {
        format!("file://{}", self.0.join("apple").display())
    }
    fn put(&self, name: &str) -> PathBuf {
        self.mark(name, "old")
    }
    fn mark(&self, name: &str, says: &str) -> PathBuf {
        let p = self.cache().join(name);
        fs::write(&p, says).unwrap();
        p
    }
}

fn quiet(_: &str) {}

#[test]
fn a_download_removes_what_cut_installs_of_other_builds_left_and_nothing_else() {
    let d = Dir::new("others");
    let ours = [
        d.put("24A1.ipsw"),
        d.mark("24A1.ipsw.once", WHOLE),
        d.put("24A2.ipsw.part"),
    ];
    let mark = d.put("24A2.ipsw.once");
    let theirs = [
        d.put("24B1.ipsw"),
        d.put("24B2.ipsw.part"),
        d.put("mine.txt"),
    ];
    let got = fetch(&d.cache(), ("25C1", &d.url()), false, &quiet).unwrap();
    assert_eq!(fs::read(got.path()).unwrap(), b"an image");
    assert!(ours.iter().all(|p| !p.exists()) && !mark.exists());
    assert!(theirs.iter().all(|p| p.exists()));
    got.installed(&quiet);
    assert!(!got.path().exists(), "an installed image needs it no more");
    assert!(!beside(got.path(), ".once").exists());
}

#[test]
fn a_kept_image_is_never_removed() {
    let d = Dir::new("kept");
    let kept = fetch(&d.cache(), ("25C1", &d.url()), true, &quiet).unwrap();
    kept.installed(&quiet);
    let at = kept.path().to_owned();
    drop(kept);
    let again = fetch(&d.cache(), ("25C1", "file:///none"), false, &quiet).unwrap();
    again.installed(&quiet);
    let e = again.unreadable("no image", &quiet);
    assert!(at.exists() && e.message.contains(&at.display().to_string()));
}

#[test]
fn an_image_left_by_a_failed_install_can_be_kept_by_the_next() {
    let d = Dir::new("then-kept");
    drop(fetch(&d.cache(), ("25C1", &d.url()), false, &quiet).unwrap());
    let kept = fetch(&d.cache(), ("25C1", "file:///none"), true, &quiet).unwrap();
    kept.installed(&quiet);
    assert!(kept.path().exists());
}

#[test]
fn a_spoiled_download_goes_so_the_next_install_gets_a_new_one() {
    let d = Dir::new("spoiled");
    let got = fetch(&d.cache(), ("25C1", &d.url()), false, &quiet).unwrap();
    let e = got.unreadable("no image", &quiet);
    assert!(e.message.contains("run again"), "{}", e.message);
    assert!(!got.path().exists());
}

#[test]
fn a_failure_says_what_stays_and_how_large_it_is() {
    let d = Dir::new("stays");
    let got = fetch(&d.cache(), ("25C1", &d.url()), false, &quiet).unwrap();
    fs::File::create(got.path())
        .and_then(|f| f.set_len(18_340_000_000))
        .unwrap();
    let e = got.stays(twin_core::code::Failure::usage("no"));
    assert!(e.message.contains("25C1.ipsw (18.3 GB)"), "{}", e.message);
}

#[test]
fn a_cut_download_an_older_twin_finished_is_not_ours_to_remove() {
    let d = Dir::new("older");
    let kept = d.put("25C1.ipsw");
    d.mark("25C1.ipsw.once", "");
    assert!(!is_ours(&kept));
    let got = fetch(&d.cache(), ("25C1", "file:///none"), false, &quiet).unwrap();
    got.installed(&quiet);
    drop(got);
    assert!(kept.is_file(), "after an install from it");
    drop(fetch(&d.cache(), ("25D1", &d.url()), false, &quiet).unwrap());
    assert!(kept.is_file(), "before the next download");
}
