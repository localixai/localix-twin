# Android

An Android twin is a copy of a device from Android's emulator, started with no window and driven
like any twin: screenshots, taps, swipes, typing, keys, waits, and commands and files through
twin's agent running inside it.

## What you need

- The Android SDK with its emulator and `adb`. Android Studio installs it in
  `~/Library/Android/sdk`; twin also looks in `$ANDROID_HOME` and `$ANDROID_SDK_ROOT`.
- At least one device (an Android Virtual Device) for Apple silicon, made in Android Studio's
  Device Manager or with `avdmanager`. twin reads devices from `~/.android/avd`, or from
  `$ANDROID_AVD_HOME`.
- The Linux agent, which a release carries beside `twin` and `scripts/guest-linux` builds in a
  checkout: the same static binary a Linux twin runs.

## Make one and start it

```sh
twin create phone --os android            # a copy of the newest device
twin create pixel --os android --from Pixel_9   # or of the device named
twin up phone --wait
twin screenshot phone
```

`twin create` copies the device into the twin copy-on-write, so it takes no space until the twin
writes, and leaves the device itself alone: Android Studio keeps using it as before. `--from`
also takes another Android twin.

`twin up` starts the emulator with no window and its own ports, puts twin's agent into the
device, and serves the device's screen to twin. The first start boots Android, in about 10
seconds on an M-series Mac. On a twin's first start twin also makes the device dark and keeps it
awake, which takes a moment once; if a step fails, it is skipped and written to the twin's log, and the twin starts as usual.

## Drive it

Every screen command works as on a macOS or Linux twin. A click is a tap, a drag is a swipe, and
the wheel scrolls. Typing sends each letter the keyboard has as its key and anything else, Cyrillic
or an emoji, as committed text.

```sh
twin click phone 360 200                  # tap
twin drag phone 350 1400 350 400          # swipe up
twin type phone "Hello"
twin key phone back                       # also gohome, power
twin wait phone --idle 800
```

To record a demo, `twin record` writes the screen into an MP4 on this Mac, every tap and swipe kept
beside it for the live camera's zoom:

```sh
twin record start phone --to ~/Movies --fps 30
twin record stop phone
twin record camera ~/Movies/phone-*.mp4 --preset short
```

Commands run in the device's shell as Android's `shell` user, and files are copied to and from
any folder that user can write, such as `/data/local/tmp` or `/sdcard`:

```sh
twin sh phone -- 'getprop ro.build.version.release'
twin put phone app.txt /sdcard/Download/app.txt
```

## Stop and resume

`twin down phone` stops the emulator. `twin down phone --suspend` saves the running device first
(about 4 seconds), and the next `twin up` starts from that state in about 2 seconds, with the apps
as they were.

## What it does not do

- Styles: `twin style apply` and the screen permissions are for macOS and Linux.
- Installing Android: twin uses the devices you already have and does not download system images.
- A real phone: twin runs emulated devices only. For iPhone, see [iPhone](ios.md).
