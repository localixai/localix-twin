//! What an Android twin is made of when the person has no Android SDK (docs/CONTRACT.md T60, T69),
//! as values: Google's own packages, each pinned to one stable version and to the SHA-256 of a
//! file whose SHA-1 is the one Google's repository lists, the terms they come under, and the
//! settings of the phone made from them.

use crate::setup::License;

/// One package: a zip of Google's repository.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Package {
    /// The version, as the repository names it.
    pub revision: &'static str,
    /// Where it is downloaded from.
    pub url: &'static str,
    /// The file it is kept as in the cache.
    pub file: &'static str,
    /// The file's SHA-256.
    pub sha256: &'static str,
    /// The file's bytes.
    pub size: u64,
    /// The bytes of what is in it.
    pub unpacked: u64,
    /// The one folder in it.
    pub inside: &'static str,
    /// Where that folder goes in the SDK.
    pub at: &'static str,
}

/// adb.
pub const PLATFORM_TOOLS: Package = Package {
    revision: "37.0.3",
    url: "https://dl.google.com/android/repository/platform-tools_r37.0.3-darwin.zip",
    file: "platform-tools_r37.0.3-darwin.zip",
    sha256: "df21339b9371fef9b19264404338dc686f59a88a1dce634b963da344909001d6",
    size: 16_597_626,
    unpacked: 40_235_542,
    inside: "platform-tools",
    at: "platform-tools",
};

/// The emulator, for Apple silicon.
pub const EMULATOR: Package = Package {
    revision: "37.3.10",
    url: "https://dl.google.com/android/repository/emulator-darwin_aarch64-16970787.zip",
    file: "emulator-darwin_aarch64-16970787.zip",
    sha256: "9824ef77c4319fe123e6446d9a8b88e49c51eea458ef85986f7fc309499ee3ac",
    size: 420_629_851,
    unpacked: 1_324_524_957,
    inside: "emulator",
    at: "emulator",
};

/// Android 16 with Google Play, for `arm64-v8a`.
pub const SYSTEM: Package = Package {
    revision: "4",
    url: "https://dl.google.com/android/repository/sys-img/google_apis_playstore/arm64-v8a-36.1_r04.zip",
    file: "arm64-v8a-playstore-36.1_r04.zip",
    sha256: "ac1e28992fb7f2859a77b16dccb45b79d45cb64032df69709bfb5e5598aa7b22",
    size: 1_958_370_801,
    unpacked: 2_509_290_043,
    inside: "arm64-v8a",
    at: "system-images/android-36.1/google_apis_playstore/arm64-v8a",
};

/// What a person reads for the version in [`SYSTEM`].
pub const SYSTEM_NAME: &str = "Android 16";

/// The terms the packages come under. The system image's own text is the SDK's with a paragraph on
/// Arm's property; Google gives it no page of its own, so the list that holds it is named.
pub const LICENSES: &[License] = &[
    License {
        name: "Android SDK License Agreement",
        url: "https://developer.android.com/studio/terms",
    },
    License {
        name: "Android SDK License Agreement for Arm system images",
        url: "https://dl.google.com/android/repository/sys-img/google_apis_playstore/sys-img2-3.xml",
    },
];

/// Which text of the terms was accepted: the SHA-1 of each, in the order of [`LICENSES`]. Another
/// text is asked for again.
pub const ACCEPTED: &str =
    "9002c006f4b8d9a16e715a9fa4df30ddb8abf9d9\n434392e8fb23341e9e0130b2702e19f236493a42\n";

/// The device made from the packages, by its name in twin's own device folder.
pub const PHONE: &str = "phone";

/// The disk of the phone, in GiB: what a person puts on it. The file grows as it fills.
const PHONE_DISK: u64 = 8;

/// The bytes the emulator wants free to make the phone's disk, a fifth more than the disk: without
/// them the phone never boots, however little of it would be written.
pub const PHONE_ROOM: u64 = PHONE_DISK * 1024 * 1024 * 1024 / 5 * 6;

/// The device's target, in both its files.
const TARGET: &str = "android-36.1";

/// The text of `<PHONE>.ini`, whose device is in the folder `at`.
#[must_use]
pub fn phone_ini(at: &str) -> String {
    format!("avd.ini.encoding=UTF-8\npath={at}\ntarget={TARGET}\n")
}

/// The text of the device's `config.ini`: a phone of 1080 by 2400 pixels, 420 an inch, set as the
/// SDK's own tools set one, its graphics left to twin (T60). Its image is named inside the SDK.
#[must_use]
pub fn phone_config() -> String {
    format!(
        "\
PlayStore.enabled=yes
abi.type=arm64-v8a
avd.ini.encoding=UTF-8
disk.dataPartition.size={PHONE_DISK}G
hw.accelerometer=yes
hw.audioInput=yes
hw.battery=yes
hw.camera.back=emulated
hw.camera.front=none
hw.cpu.arch=arm64
hw.cpu.ncore=4
hw.dPad=no
hw.device.manufacturer=Google
hw.device.name=pixel_8
hw.gps=yes
hw.gpu.enabled=yes
hw.gpu.mode=auto
hw.gyroscope=yes
hw.initialOrientation=portrait
hw.keyboard=yes
hw.lcd.density=420
hw.lcd.height=2400
hw.lcd.width=1080
hw.mainKeys=no
hw.ramSize=4096
hw.sdCard=no
hw.sensors.orientation=yes
hw.sensors.proximity=yes
hw.trackBall=no
image.sysdir.1={}/
runtime.network.latency=none
runtime.network.speed=full
showDeviceFrame=no
tag.display=Google Play
tag.id=google_apis_playstore
target={TARGET}
vm.heapSize=228M
",
        SYSTEM.at
    )
}

#[cfg(test)]
#[path = "android_packages_tests.rs"]
mod tests;
