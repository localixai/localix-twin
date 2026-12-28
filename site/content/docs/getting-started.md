# Getting started

Install twin and capture your first screenshot with Ubuntu, macOS, Android or iOS.

## What it needs

- A Mac with Apple silicon, on macOS 15 or newer.
- For a macOS guest only, about 40 GB of free disk for the first image: the download from Apple is 18 GB and stays
  beside the new image until macOS is installed.

## Install twin

```sh
curl -fsSL https://raw.githubusercontent.com/localixai/localix-twin/main/install.sh | sh
export PATH="$HOME/.local/bin:$PATH"
```

The latest release: one binary for Apple silicon, signed with a Developer ID and
notarized by Apple. The script checks it against `SHA256SUMS` from the
[release page](https://github.com/localixai/localix-twin/releases/latest) before it writes anything;
run it again to update. An agent can do the whole setup itself from
[INSTALL.md](https://github.com/localixai/localix-twin/blob/main/INSTALL.md).
Add the export line to your shell profile to keep `twin` available in new terminals.

## Try Ubuntu

```sh
twin create box --os linux && twin up box --wait
twin sh box -- 'uname -a'
twin screenshot box -o box.png
open box.png
```

The first time, this makes the `ubuntu` image from Ubuntu's cloud image in about 45 seconds; every
twin after shows its desktop in about 4. See [Images](images.md#linux).

Stop the VM with `twin down box`. To delete its disk too, run `twin rm box` after shutdown.

## Install macOS

```sh
twin image install tahoe
```

This asks Apple for the newest macOS this Mac can run, downloads it (resuming if the download is
cut), installs it, and makes it ready for an agent with nobody at the screen: the user `twin`
logged in, twin's agent with its permissions, the developer tools, a Retina display. On a 24 GB
Mac the download took 14 minutes, the install 3 and making it ready about 8. What it does is in
[Images](images.md).

### Clone and test macOS

```sh
twin create work --from tahoe         # a clone: a hundredth of a second, almost no disk
twin up work --wait                   # back once the guest's agent answers, about 4 s
twin sh work -- 'node -v && bun -v'
twin screenshot work -o work.png
twin down work                        # about 6 s
twin rm work
```

Every command takes `--json` for a machine-readable answer. Exit codes and errors are the same in
every command: see [Commands](commands.md#exit-codes).

## Try Android or iOS

```sh
twin setup android --accept-licenses                     # Google's emulator and Android 16, once
twin create pixel --os android && twin up pixel --wait
twin setup ios --accept-licenses                         # Xcode's license and iOS, once
twin create iphone --os ios && twin up iphone --wait     # a device of Xcode's iOS Simulator
```

`twin setup` brings what each needs and says how far it is; run it without `--accept-licenses` to
see whose terms they are. Android Studio is not needed; Xcode is, and comes from the App Store.
Both are ready in 10 to 20 seconds. See [Android](android.md) and [iPhone](ios.md).

## Use it from Claude Code

```sh
claude plugin marketplace add localixai/localix-twin
claude plugin install localix-twin@localix-twin
```

The plugin starts `twin mcp` and gives Claude three skills: driving a twin, styling one, and
recording a demo. See
[Agents](agents.md).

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
