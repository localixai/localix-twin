//! The Android SDK on this Mac, as the `emulator` engine uses it (docs/CONTRACT.md T60): where
//! the SDK and its tools are, the Android Virtual Devices a twin can be made from, a device cloned
//! into a twin's folder (copy-on-write, so a clone costs no space until it differs), and the
//! token a running emulator's control service asks for.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use twin_core::code::{Code, Failure};

/// The device's name inside a twin's folder: `device.ini` and `device.avd/`.
pub const DEVICE: &str = "device";

fn home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from)
}

fn io(what: &str, path: &Path, e: &std::io::Error) -> Failure {
    Failure::new(Code::Engine, format!("{what} {}: {e}", path.display()))
}

/// The SDK: `$ANDROID_HOME`, `$ANDROID_SDK_ROOT`, then Android Studio's default.
///
/// # Errors
/// `not_found` when none of them holds the emulator and adb.
pub fn sdk() -> Result<PathBuf, Failure> {
    let candidates = ["ANDROID_HOME", "ANDROID_SDK_ROOT"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .chain([home().join("Library/Android/sdk")]);
    for dir in candidates {
        if dir.join("emulator/emulator").is_file() && dir.join("platform-tools/adb").is_file() {
            return Ok(dir);
        }
    }
    Err(Failure::new(
        Code::NotFound,
        "no Android SDK with the emulator and adb: install Android Studio, or set ANDROID_HOME",
    ))
}

/// adb.
///
/// # Errors
/// As `sdk`.
pub fn adb() -> Result<PathBuf, Failure> {
    Ok(sdk()?.join("platform-tools/adb"))
}

/// The emulator.
///
/// # Errors
/// As `sdk`.
pub fn emulator() -> Result<PathBuf, Failure> {
    Ok(sdk()?.join("emulator/emulator"))
}

/// Where the person's devices are: `$ANDROID_AVD_HOME`, else `~/.android/avd`.
#[must_use]
pub fn avd_home() -> PathBuf {
    std::env::var_os("ANDROID_AVD_HOME").map_or_else(|| home().join(".android/avd"), PathBuf::from)
}

/// The value of `key` in an `.ini` file's text.
fn ini<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .filter_map(|l| l.split_once('='))
        .find(|(k, _)| k.trim() == key)
        .map(|(_, v)| v.trim())
}

/// The person's devices by name, sorted.
#[must_use]
pub fn avds() -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(avd_home())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.strip_suffix(".ini").map(str::to_owned)
        })
        .collect();
    out.sort();
    out
}

/// Clones device `from` (in `home`, an AVD folder) into `vm` as `device`.
///
/// # Errors
/// `not_found` for an unknown device, `exists` when `vm` exists, `engine` when copying fails.
pub fn clone_avd(home: &Path, from: &str, vm: &Path) -> Result<(), Failure> {
    let ini_path = home.join(format!("{from}.ini"));
    let text = fs::read_to_string(&ini_path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            Failure::new(
                Code::NotFound,
                format!("no Android device {from} in {}", home.display()),
            )
        } else {
            io("cannot read", &ini_path, &e)
        }
    })?;
    let src = ini(&text, "path").map_or_else(|| home.join(format!("{from}.avd")), PathBuf::from);
    if vm.exists() {
        return Err(Failure::new(
            Code::Exists,
            format!("{} exists", vm.display()),
        ));
    }
    fs::create_dir_all(vm).map_err(|e| io("cannot make", vm, &e))?;
    let dst = vm.join(format!("{DEVICE}.avd"));
    // macOS's `cp -c` clones each file (APFS clonefile): no space is taken until the copy
    // differs. Elsewhere (CI's Linux) GNU cp shares blocks where the file system can.
    let clone = if cfg!(target_os = "macos") {
        "-c"
    } else {
        "--reflink=auto"
    };
    let out = Command::new("cp")
        .arg(clone)
        .arg("-R")
        .arg(&src)
        .arg(&dst)
        .output()
        .map_err(|e| io("cannot run cp for", &src, &e))?;
    if !out.status.success() {
        return Err(Failure::new(
            Code::Engine,
            format!(
                "cannot clone {}: {}",
                src.display(),
                String::from_utf8_lossy(&out.stderr).trim()
            ),
        ));
    }
    for e in fs::read_dir(&dst).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().ends_with(".lock") {
            let _ = fs::remove_file(e.path()).or_else(|_| fs::remove_dir_all(e.path()));
        }
    }
    let target = ini(&text, "target").unwrap_or("android");
    let out_ini = format!(
        "avd.ini.encoding=UTF-8\npath={}\ntarget={target}\n",
        dst.display()
    );
    fs::write(vm.join(format!("{DEVICE}.ini")), out_ini)
        .map_err(|e| io("cannot write", &vm.join(format!("{DEVICE}.ini")), &e))
}

/// What the device in a twin's folder is set to, as its `config.ini` says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Panel {
    /// Its panel is built wider than high, as a tablet's may be.
    pub wide: bool,
    /// Its pixels a point.
    pub scale: f64,
}

fn set_to<'a>(ini: &'a str, key: &str) -> Option<&'a str> {
    ini.lines()
        .filter_map(|l| l.split_once('='))
        .find(|(k, _)| k.trim() == key)
        .map(|(_, v)| v.trim())
}

/// The panel of the device whose settings are `ini`.
#[must_use]
pub fn panel(ini: &str) -> Panel {
    let n = |key| set_to(ini, key).and_then(|v| v.parse::<u32>().ok());
    // Android counts a point as a 160th of an inch.
    let scale = n("hw.lcd.density").map_or(1.0, |d| f64::from(d) / 160.0);
    Panel {
        wide: n("hw.lcd.width") > n("hw.lcd.height"),
        scale: if scale >= 1.0 { scale } else { 1.0 },
    }
}

/// How the emulator is told to draw the device whose settings are `ini`: with this Mac's own graphics
/// where the device leaves it open. Left to itself, an emulator without a window draws in software,
/// on four of the Mac's cores and at a third of the pictures (T60). The guest is offered no Vulkan
/// then: through the Mac's graphics an app using it can lose the device, and the emulator ends with
/// it. A state is loaded only by an emulator that draws as the one that saved it did, whose settings
/// are `saved`.
#[must_use]
pub fn graphics(ini: &str, saved: Option<&str>) -> &'static [&'static str] {
    let open = matches!(set_to(ini, "hw.gpu.mode"), None | Some("auto"));
    if open && saved.is_none_or(|s| set_to(s, "hw.gpu.mode") == Some("host")) {
        &["-gpu", "host", "-feature", "-Vulkan"]
    } else {
        &[]
    }
}

/// The control service's token of the emulator `pid`, from the file it writes while it runs.
#[must_use]
pub fn grpc_token(pid: u32) -> Option<String> {
    let file = home().join(format!(
        "Library/Caches/TemporaryItems/avd/running/pid_{pid}.ini"
    ));
    let text = fs::read_to_string(file).ok()?;
    ini(&text, "grpc.token").map(str::to_owned)
}

#[cfg(test)]
#[path = "android_sdk_tests.rs"]
mod tests;
