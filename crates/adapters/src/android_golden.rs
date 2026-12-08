//! An Android twin's golden settings (docs/CONTRACT.md T60): dark and never asleep, put into the
//! device once, on the twin's first start, before it is ready. A twin cloned from this one carries
//! the mark and its settings. Best effort through and through: a step that fails is skipped and said in the log, and
//! the twin starts as it would without them.

use crate::android_sdk::DEVICE;
use crate::emulator_boot::adb;
use std::fs;
use std::io::Write;
use std::path::Path;
use twin_core::code::{Code, Failure};

/// The script, run as adb's shell user.
const GOLDEN: &str = include_str!("../../../images/android/golden.sh");

/// In the device's folder, so a clone of the twin carries it: the settings are in.
pub const MARK: &str = "localix-golden";

/// Where the script goes in the guest.
const GUEST_SCRIPT: &str = "/data/local/tmp/localix-golden.sh";

fn io(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {e}"))
}

fn text(p: &Path) -> Result<&str, Failure> {
    p.to_str()
        .ok_or_else(|| Failure::new(Code::Engine, "a path that is not UTF-8"))
}

/// Puts the golden settings into the device on `serial` unless the twin in `vm` has them; what was
/// done, or why not, goes to `log`. The mark is written either way: a failed attempt is not paid
/// again at every start.
pub fn apply_once(serial: &str, vm: &Path, log: &mut impl Write) {
    let mark = vm.join(format!("{DEVICE}.avd")).join(MARK);
    if mark.exists() {
        return;
    }
    let started = crate::clock::now();
    match apply(serial, vm) {
        Ok(said) => {
            let _ = writeln!(log, "{said}");
        }
        Err(e) => {
            let _ = writeln!(log, "golden: skipped: {}", e.message);
        }
    }
    let _ = writeln!(log, "golden: {} ms", started.elapsed().as_millis());
    let _ = fs::write(&mark, "");
}

fn apply(serial: &str, vm: &Path) -> Result<String, Failure> {
    let script = vm.join("localix-golden.sh");
    fs::write(&script, GOLDEN).map_err(|e| io("the script", e))?;
    let pushed = adb(serial, &["push", text(&script)?, GUEST_SCRIPT]);
    let _ = fs::remove_file(&script);
    pushed?;
    adb(
        serial,
        &["shell", &format!("sh {GUEST_SCRIPT}; rm -f {GUEST_SCRIPT}")],
    )
}
