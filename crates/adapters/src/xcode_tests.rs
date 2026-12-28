//! Tests of finding Xcode and asking it, on stand-ins: folders with scripts where its tools are.

use super::{Stands, Xcode, bring_ios, quoted, stands};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use twin_core::code::Code;

const WITHIN: Duration = Duration::from_secs(20);

/// An `/Applications` of the test's own, removed with it.
pub(crate) struct Apps(pub(crate) PathBuf);

impl Drop for Apps {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn script(at: &Path, text: &str) {
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    // Put in place whole and runnable, as whoever waits for it looks at once.
    let half = at.with_extension("half");
    fs::write(&half, format!("#!/bin/sh\n{text}\n")).unwrap();
    fs::set_permissions(&half, fs::Permissions::from_mode(0o755)).unwrap();
    fs::rename(&half, at).unwrap();
}

impl Apps {
    pub(crate) fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("twin-xcode-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("apps")).unwrap();
        Self(root)
    }

    pub(crate) fn xcode(&self) -> Xcode {
        Xcode {
            chosen: None,
            selects: false,
            apps: self.0.join("apps"),
            osascript: self.0.join("osascript"),
        }
    }

    /// Puts an Xcode among the applications; its folder of tools. Its licence is accepted once
    /// `accepted` is in the root, and it runs iOS once `ios` is.
    pub(crate) fn install(&self, name: &str) -> PathBuf {
        let root = self.0.display();
        let app = self.0.join(format!("coming-{name}"));
        let bin = app.join("Contents/Developer/usr/bin");
        script(
            &bin.join("simctl"),
            &format!(
                "test -f {root}/ios || {{ echo '{{\"runtimes\":[]}}'; exit 0; }}\n\
                 echo '{{\"runtimes\":[{{\"isAvailable\":true,\"version\":\"27.0\",\
                 \"identifier\":\"r.iOS-27\",\"platform\":\"iOS\",\"supportedDeviceTypes\":\
                 [{{\"name\":\"iPhone 18 Pro\",\"identifier\":\"t.18\"}}]}}]}}'"
            ),
        );
        script(
            &bin.join("xcodebuild"),
            &format!(
                "case \"$1$2\" in\n\
                 -licensecheck|-checkFirstLaunchStatus) test -f {root}/accepted ;;\n\
                 -licenseaccept|-runFirstLaunch) touch {root}/accepted ;;\n\
                 -downloadPlatformiOS)\n\
                 test -f {root}/refuses && {{ echo 'no network' >&2; exit 70; }}\n\
                 printf 'Finding content...\\n'\n\
                 printf 'Downloading iOS 27.0 Simulator (24A434): 25.0%% (2 GB of 8 GB)\\r'\n\
                 printf 'Downloading iOS 27.0 Simulator (24A434): 100.0%% (8 GB of 8 GB)\\n'\n\
                 touch {root}/ios ;;\n\
                 esac"
            ),
        );
        fs::write(app.join("Contents/version.plist"), "").unwrap();
        let to = self.0.join("apps").join(name);
        fs::rename(&app, &to).unwrap();
        to.join("Contents/Developer")
    }
}

#[test]
fn the_newest_whole_xcode_is_the_one() {
    let apps = Apps::new("newest");
    let xcode = apps.xcode();
    assert_eq!(xcode.developer().unwrap_err().code, Code::NotFound);
    apps.install("Xcode-26.0.0.app");
    let newest = apps.install("Xcode-27.0.0.app");
    // One still being copied, and an application that only sounds like it.
    fs::create_dir_all(apps.0.join("apps/Xcode-28.0.0.app/Contents")).unwrap();
    fs::create_dir_all(apps.0.join("apps/Xcodes.app/Contents")).unwrap();
    assert_eq!(xcode.developer().unwrap(), newest);
    let chosen = Xcode {
        chosen: Some(apps.0.join("nowhere")),
        ..apps.xcode()
    };
    assert_eq!(chosen.developer().unwrap_err().code, Code::NotFound);
}

#[test]
fn xcode_says_how_it_stands_and_brings_ios() {
    let apps = Apps::new("stands");
    let developer = apps.install("Xcode.app");
    let how = |accepted, runs_ios| Stands { accepted, runs_ios };
    assert_eq!(stands(&developer, WITHIN), how(false, false));
    fs::write(apps.0.join("accepted"), "").unwrap();
    assert_eq!(stands(&developer, WITHIN), how(true, false));
    let mut heard = Vec::new();
    bring_ios(&developer, |have, size| heard.push((have, size))).unwrap();
    assert_eq!(
        heard,
        [
            (2_000_000_000, 8_000_000_000),
            (8_000_000_000, 8_000_000_000)
        ]
    );
    assert_eq!(stands(&developer, WITHIN), how(true, true));
    fs::write(apps.0.join("refuses"), "").unwrap();
    let e = bring_ios(&developer, |_, _| {}).unwrap_err();
    assert!(e.message.contains("no network"), "{}", e.message);
}

#[test]
fn an_xcode_that_does_not_answer_in_time_is_not_waited_for() {
    let apps = Apps::new("slow");
    let developer = apps.install("Xcode.app");
    script(&developer.join("usr/bin/xcodebuild"), "exec sleep 5");
    let started = crate::clock::now();
    assert!(!stands(&developer, Duration::from_millis(200)).accepted);
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn an_administrator_is_asked_once_for_both_and_may_say_no() {
    let apps = Apps::new("admin");
    let developer = apps.install("Xcode.app");
    // What the dialog is given is run as the shell of the real one would run it.
    script(
        &apps.xcode().osascript,
        "test \"$1\" = -e && exec /bin/sh -c \"$3\"",
    );
    apps.xcode().accept(&developer).unwrap();
    assert!(stands(&developer, WITHIN).accepted);
    script(
        &apps.xcode().osascript,
        "echo 'execution error: User canceled. (-128)' >&2; exit 1",
    );
    let e = apps.xcode().accept(&developer).unwrap_err();
    assert_eq!(e.code, Code::Consent);
    assert_eq!(quoted("/a b/it's"), r"'/a b/it'\''s'");
}
