# Android

An Android twin is a copy of a device from Android's emulator, started with no window and driven
like any twin: screenshots, taps, swipes, typing, keys, waits, and commands and files through
twin's agent running inside it.

## What you need

```sh
twin setup android                      # names Google's terms and where to read them
twin setup android --accept-licenses    # accepts them and brings what is missing
```

This downloads Google's emulator, `adb` and Android 16 with Google Play, about 2.4 GB, and makes a
phone from them. It needs no Android Studio and no Java, and keeps everything in twin's own folder.
Have about 17 GB free: it unpacks what it downloads, and the emulator wants room for the phone's own
8 GB disk, which fills only as you use it. A download that is cut goes on from where it was when you run
it again, and `twin setup android --check` only says how it stands.

If you have Android Studio with a device, there is nothing to set up: twin copies your device and
changes nothing in your SDK. It looks for the SDK in `$ANDROID_HOME`, `$ANDROID_SDK_ROOT` and
`~/Library/Android/sdk`, and for devices in `$ANDROID_AVD_HOME` or `~/.android/avd`.

You also need:

- The Linux agent, which a release carries beside `twin` and `scripts/guest-linux` builds in a
  checkout: the same static binary a Linux twin runs.

## Make one and start it

```sh
twin create phone --os android            # your newest device, or the phone twin set up
twin create pixel --os android --from Pixel_9   # or of the device named
twin up phone --wait
twin screenshot phone
```

`twin create` copies the device into the twin copy-on-write, so it takes no space until the twin
writes, and leaves the device itself alone: Android Studio keeps using it as before. `--from`
also takes another Android twin.

`twin up` starts the emulator with no window and its own ports, puts twin's agent into the
device, and serves the device's screen to twin. The first start boots Android, in about 10
seconds on an M-series Mac, or about 20 for the phone twin set up, which starts for the first time. On a twin's first start twin also makes the device dark and keeps it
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
- Other Android versions: `twin setup` brings one, Android 16. For another, make a device in Android
  Studio and name it with `--from`.
- A real phone: twin runs emulated devices only. For iPhone, see [iPhone](ios.md).
