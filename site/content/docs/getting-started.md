# Getting started

Install twin, install macOS from Apple once, and make a twin that answers commands.

## What it needs

- A Mac with Apple silicon, on macOS 15 or newer.
- About 25 GB of free disk for the first image: the download from Apple is 18 GB and is removed
  once the image is made.

## Install twin

```sh
mkdir -p ~/.local/bin && curl -fsSL \
  https://github.com/localixai/localix-twin/releases/latest/download/twin-macos-arm64.tar.gz |
  tar -xz -C ~/.local/bin
```

The latest release: one binary for Apple silicon, signed with a Developer ID and
notarized by Apple. `SHA256SUMS` beside it on the
[release page](https://github.com/localixai/localix-twin/releases/latest) holds its checksum.
Put `~/.local/bin` on your `PATH` if it is not.

## Build from source

With Rust (the version in `rust-toolchain.toml` is installed by `rustup` on the first build):

```sh
git clone https://github.com/localixai/localix-twin
cd localix-twin
cargo build --release
scripts/sign target/release/twin
```

A program that runs virtual machines needs Apple's virtualization entitlement, and a build
removes it: `scripts/sign` signs the binary with it again. Run it after every build. Without it,
`twin up` stops with a message that names the fix.

## Install macOS

```sh
twin image install tahoe
```

This asks Apple for the newest macOS this Mac can run, downloads it (resuming if the download is
cut), installs it, and makes it ready for an agent with nobody at the screen: the user `twin`
logged in, twin's agent with its permissions, the developer tools, a Retina display. On a 24 GB
Mac the download took 14 minutes, the install 3 and making it ready about 8. What it does is in
[Images](images.md).

### Or Ubuntu

```sh
twin create box --os linux && twin up box --wait
```

The first time, this makes the `ubuntu` image from Ubuntu's cloud image in about 45 seconds; every
twin after starts in about 2. See [Images](images.md#linux).

### Or a phone

```sh
twin create pixel --os android && twin up pixel --wait   # a copy of an Android Studio device
twin create iphone --os ios && twin up iphone --wait     # a device of Xcode's iOS Simulator
```

Both need their own tools on the Mac (Android Studio with a device, Xcode with the iOS platform)
and are ready in about 10 seconds. See [Android](android.md) and [iPhone](ios.md).

## Make a twin

```sh
twin create work --from tahoe         # a clone: a hundredth of a second, almost no disk
twin up work --wait                   # back once the guest's agent answers, about 17 s
twin sh work -- 'node -v && bun -v'
twin screenshot work -o work.png
twin down work                        # about 6 s
twin rm work
```

Every command takes `--json` for a machine-readable answer. Exit codes and errors are the same in
every command: see [Commands](commands.md#exit-codes).

## Use it from Claude Code

```sh
claude plugin marketplace add localixai/localix-twin
claude plugin install localix-twin@localix-twin
```

The plugin starts `twin mcp` and gives Claude three skills: driving a twin, styling one, and
recording a demo. See
[Agents](agents.md).
