//! Tests of twin's own Android SDK, on small packages of the test's own.

use super::{AndroidOwn, LIST, is_whole};
use crate::restore_cache::beside;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use twin_core::android_packages::{PHONE, Package};

struct Home(PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn home(name: &str) -> Home {
    let home = std::env::temp_dir().join(format!("twin-own-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    fs::create_dir_all(&home).unwrap();
    Home(home)
}

/// Text that lives as long as a package's.
fn kept(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

/// A package served from a file: `tool/bin/run`, which runs, and `tool/lib/link` to it.
fn package(home: &Home) -> Package {
    let tool = home.0.join("made/tool");
    fs::create_dir_all(tool.join("bin")).unwrap();
    fs::create_dir_all(tool.join("lib")).unwrap();
    fs::write(tool.join("bin/run"), "#!/bin/sh\necho runs\n").unwrap();
    std::os::unix::fs::symlink("../bin/run", tool.join("lib/link")).unwrap();
    let zip = home.0.join("served.zip");
    let zipped = Command::new("/bin/sh")
        .arg("-c")
        .arg("chmod 755 tool/bin/run && /usr/bin/zip -qry ../served.zip tool")
        .current_dir(home.0.join("made"))
        .status()
        .unwrap();
    assert!(zipped.success());
    let sum = Command::new("/usr/bin/shasum")
        .args(["-a", "256"])
        .arg(&zip)
        .output()
        .unwrap();
    let sum = String::from_utf8(sum.stdout).unwrap();
    Package {
        revision: "1",
        url: kept(format!("file://{}", zip.display())),
        file: "tool.zip",
        sha256: kept(sum.split_whitespace().next().unwrap().to_owned()),
        size: fs::metadata(&zip).unwrap().len(),
        unpacked: 100,
        inside: "tool",
        at: "deep/tool",
    }
}

#[test]
fn a_package_is_unpacked_whole_and_one_that_lost_a_file_is_brought_again() {
    let home = home("package");
    let (own, p) = (AndroidOwn::new(&home.0), package(&home));
    assert_eq!((own.has(&p), own.here(&p)), (false, 0));
    let hold = own.hold(&mut |_| {}).unwrap();
    let mut heard = 0;
    own.bring(&p, &hold, &|_| {}, &mut |have, _| heard = have)
        .unwrap();
    assert_eq!(heard, p.size);
    assert!(own.has(&p));
    let tool = home.0.join("android/sdk/deep/tool");
    let ran = Command::new(tool.join("lib/link")).output().unwrap();
    assert_eq!(ran.stdout, b"runs\n", "its modes and links are kept");
    assert!(home.0.join("android/sdk/platforms").is_dir());
    let cached = home.0.join("cache/android/tool.zip");
    assert!(!cached.exists() && !beside(&cached, ".unpacking").exists());

    fs::write(tool.join("more"), "what the program itself left").unwrap();
    assert!(own.has(&p));
    fs::remove_file(tool.join("bin/run")).unwrap();
    assert!(!own.has(&p));
    own.bring(&p, &hold, &|_| {}, &mut |_, _| {}).unwrap();
    assert!(own.has(&p) && !tool.join("more").exists());
    fs::write(tool.join("bin/run"), "cut").unwrap();
    assert!(!is_whole(&tool), "a file of another length is not it");
    fs::write(tool.join(LIST), "").unwrap();
    assert!(!is_whole(&tool));
}

#[test]
fn the_phone_and_the_terms_are_there_once_made() {
    let home = home("phone");
    let own = AndroidOwn::new(&home.0);
    assert!(!own.has_phone() && !own.accepted());
    own.make_phone().unwrap();
    own.make_phone().unwrap();
    assert!(own.has_phone() && !own.is_ready());
    let ini = fs::read_to_string(home.0.join(format!("android/avd/{PHONE}.ini"))).unwrap();
    let avd = home.0.join(format!("android/avd/{PHONE}.avd"));
    assert!(ini.contains(&format!("path={}\n", avd.display())), "{ini}");
    own.accept().unwrap();
    assert!(own.accepted());
    fs::write(home.0.join("android/accepted"), "other terms").unwrap();
    assert!(!own.accepted());
}
