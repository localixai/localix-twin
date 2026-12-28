//! The Android SDKs on this Mac, as the `emulator` engine uses them (docs/CONTRACT.md T60): where the
//! person's and twin's own are and which of them a device runs on, the Android Virtual Devices a twin can be made from, a device cloned
//! into a twin's folder (copy-on-write, so a clone costs no space until it differs), and the
//! token a running emulator's control service asks for.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;
use twin_core::code::{Code, Failure};

/// The device's name inside a twin's folder: `device.ini` and `device.avd/`.
pub const DEVICE: &str = "device";

fn home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from)
}

fn io(what: &str, path: &Path, e: &std::io::Error) -> Failure {
    Failure::new(Code::Engine, format!("{what} {}: {e}", path.display()))
}

/// Whether `dir` holds the emulator and adb.
fn has_tools(dir: &Path) -> bool {
    dir.join("emulator/emulator").is_file() && dir.join("platform-tools/adb").is_file()
}

/// The person's SDKs that hold the emulator and adb: `$ANDROID_HOME`, `$ANDROID_SDK_ROOT`, then
/// Android Studio's default. twin changes nothing in them.
pub(crate) fn persons() -> Vec<PathBuf> {
    ["ANDROID_HOME", "ANDROID_SDK_ROOT"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .chain([home().join("Library/Android/sdk")])
        .filter(|dir| has_tools(dir))
        .collect()
}

/// Every SDK a device may run on: the person's, then `own`, the one twin brought (T69).
fn all(own: &Path) -> Vec<PathBuf> {
    let mut all = persons();
    all.extend([own.to_owned()].into_iter().filter(|dir| has_tools(dir)));
    all
}

/// The Android system the device in the folder `avd` runs, as its settings name it: inside an SDK.
pub(crate) fn system_of(avd: &Path) -> Option<String> {
    let text = fs::read_to_string(avd.join("config.ini")).ok()?;
    let at = ini(&text, "image.sysdir.1")?.trim_end_matches('/');
    (!at.is_empty()).then(|| at.to_owned())
}

/// Whether `sdk` holds the system the device in `avd` runs; a device that names none is taken as it
/// is, for the emulator to say.
fn runs(sdk: &Path, avd: &Path) -> bool {
    system_of(avd).is_none_or(|at| sdk.join(at).join("system.img").is_file())
}

/// Whether some SDK of this Mac holds the system the device in the folder `avd` runs.
pub(crate) fn is_whole(own: &Path, avd: &Path) -> bool {
    all(own).iter().any(|sdk| runs(sdk, avd))
}

/// The SDK the device of the twin in `vm` runs on: the first that holds its system, else the first
/// there is.
///
/// # Errors
/// `not_found` when there is none with the emulator and adb.
pub fn sdk_of(vm: &Path) -> Result<PathBuf, Failure> {
    // `<home>/twins/<name>/vm`.
    let own = vm.ancestors().nth(3).map(own).unwrap_or_default();
    let mut all = all(&own);
    let avd = vm.join(format!("{DEVICE}.avd"));
    let at = all.iter().position(|sdk| runs(sdk, &avd)).unwrap_or(0);
    if at < all.len() {
        return Ok(all.swap_remove(at));
    }
    Err(not_set_up())
}

/// What a command says when Android is not there.
pub(crate) fn not_set_up() -> Failure {
    Failure::new(
        Code::NotFound,
        "Android is not set up on this Mac: `twin setup android` brings it",
    )
}

/// The SDK twin brings, in the home `home`.
pub(crate) fn own(home: &Path) -> PathBuf {
    home.join("android/sdk")
}

/// The folder of the devices twin makes, in the home `home`.
pub(crate) fn own_avds(home: &Path) -> PathBuf {
    home.join("android/avd")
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

/// Where the files of device `name` in the AVD folder `home` are.
fn avd_dir(home: &Path, name: &str, ini_text: &str) -> PathBuf {
    ini(ini_text, "path").map_or_else(|| home.join(format!("{name}.avd")), PathBuf::from)
}

/// The person's device a twin is made from when none is named: the most recently changed of those an
/// SDK of theirs can run.
pub(crate) fn persons_device() -> Option<String> {
    let (home, sdks) = (avd_home(), persons());
    let changed = |ini: &Path| {
        fs::metadata(ini)
            .and_then(|m| m.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH)
    };
    avds()
        .into_iter()
        .filter(|name| {
            let text = fs::read_to_string(home.join(format!("{name}.ini"))).unwrap_or_default();
            let avd = avd_dir(&home, name, &text);
            sdks.iter().any(|sdk| runs(sdk, &avd))
        })
        .max_by_key(|name| changed(&home.join(format!("{name}.ini"))))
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
    let src = avd_dir(home, from, &text);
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

/// The panel of the device whose settings are `set`.
#[must_use]
pub fn panel(set: &str) -> Panel {
    let n = |key| ini(set, key).and_then(|v| v.parse::<u32>().ok());
    // Android counts a point as a 160th of an inch.
    let scale = n("hw.lcd.density").map_or(1.0, |d| f64::from(d) / 160.0);
    Panel {
        wide: n("hw.lcd.width") > n("hw.lcd.height"),
        scale: if scale >= 1.0 { scale } else { 1.0 },
    }
}

/// How the emulator is told to draw the device whose settings are `set`: with this Mac's own graphics
/// where the device leaves it open. Left to itself, an emulator without a window draws in software,
/// on four of the Mac's cores and at a third of the pictures (T60). The guest is offered no Vulkan
/// then: through the Mac's graphics an app using it can lose the device, and the emulator ends with
/// it. A state is loaded only by an emulator that draws as the one that saved it did, whose settings
/// are `saved`.
#[must_use]
pub fn graphics(set: &str, saved: Option<&str>) -> &'static [&'static str] {
    let open = matches!(ini(set, "hw.gpu.mode"), None | Some("auto"));
    if open && saved.is_none_or(|s| ini(s, "hw.gpu.mode") == Some("host")) {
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
