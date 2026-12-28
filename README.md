<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo.svg">
    <img src="assets/logo-light.svg" width="72" height="72" alt="localix-twin">
  </picture>
</p>

<h1 align="center">localix-twin</h1>

<p align="center">
  <strong>Give your AI agent its own screen</strong>
</p>

<p align="center">
  A clean Mac, Linux box, Android phone or iPhone for your coding agent to test on, run locally on
  Apple silicon.<br>
  It installs your app, clicks through it and records the run while you keep using your Mac.
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-black" alt="MIT License"></a>
  <img src="https://img.shields.io/badge/macOS%2015%2B%20%C2%B7%20Apple%20silicon-black" alt="macOS 15 or newer on Apple silicon">
  <a href="https://buymeacoffee.com/localix"><img src="https://img.shields.io/badge/Buy%20us%20a%20coffee-black?logo=buymeacoffee&logoColor=white" alt="Buy us a coffee"></a>
</p>

<p align="center">
  <a href="#quick-start">Quick start</a> ·
  <a href="#connect-an-agent">MCP &amp; Claude Code</a> ·
  <a href="#example-a-macos-runner-for-github-actions">GitHub Actions</a> ·
  <a href="#documentation">Docs</a> ·
  <a href="CHANGELOG.md">Changelog</a> ·
  <a href="https://twin.localix.ai">twin.localix.ai</a>
</p>

<p align="center">
  <img src="assets/tested.jpg" width="860" alt="The same expense tracker open in two twins: in Safari on a macOS desktop and in Chrome on an Android phone">
</p>

Your own Mac has your settings, your files and last week's build on it, so "works here" says little
about a new user's first launch. A twin is a machine that has never seen your app. The agent tests
there, shows you the screenshots or the video, and the twin is deleted.

- **Clean every time.** Each twin is a copy of one image: a new Mac is up in about 4 seconds, Linux in
  about 4.
- **Out of your way.** Your pointer stays yours, and the host needs no Screen Recording or
  Accessibility permission.
- **Any agent.** One binary, `twin`, is a CLI and an MCP server.

## Quick start

**Let your agent do it.** Paste this into Claude Code or any agent with a shell:

> Install localix-twin by following https://github.com/localixai/localix-twin/blob/main/INSTALL.md
> and show me a screenshot of the Linux desktop it starts.

**Or by hand**, on Apple silicon with macOS 15+:

```sh
curl -fsSL https://raw.githubusercontent.com/localixai/localix-twin/main/install.sh | sh
```

It checks the [signed and notarized release](https://github.com/localixai/localix-twin/releases/latest)
against its SHA-256 and puts it in `~/.local/bin`. Run it again to update.

### Capture your first desktop

Start with Ubuntu 24.04. Twin downloads the cloud image on first use (about 230 MB)
and sets up an Xfce desktop. You can skip the macOS image download.

```sh
twin create box --os linux
twin up box --wait
twin sh box -- 'uname -a'
twin screenshot box -o box.png
open box.png
```

You should see the guest desktop in `box.png`. Leave `box` running for the agent example below,
or stop it with `twin down box`. To delete the stopped VM and its disk, run `twin rm box`.

<details>
<summary><strong>Run macOS instead</strong> · about 40 GB free for the first image</summary>

Install once from Apple (about 30 minutes), then clone the prepared image for each test.

```sh
twin image install tahoe
twin create work --from tahoe
twin up work --wait
twin screenshot work -o work.png
```

</details>

<details>
<summary><strong>An Android or iPhone twin</strong></summary>

`twin setup` brings what a system needs, once, and shows how far it is. Android takes about 2.4 GB
from Google and needs no Android Studio; if you have it, twin copies your own device instead.
iPhone needs Xcode, which you get from the App Store; twin does the rest. Both start with no
window, ready in 10 to 20 seconds:

```sh
twin setup android --accept-licenses    # Google's terms: `twin setup android` alone names them
twin setup ios --accept-licenses        # Xcode's terms
twin create pixel --os android && twin up pixel --wait
twin create iphone --os ios && twin up iphone --wait
twin screenshot iphone
```

See [Android](https://twin.localix.ai/docs/android) and [iPhone](https://twin.localix.ai/docs/ios).

</details>

## Connect an agent

**Claude Code** users can install the plugin after installing `twin`.

```sh
claude plugin marketplace add localixai/localix-twin
claude plugin install localix-twin@localix-twin
```

The plugin starts `twin mcp` from `$TWIN_BIN`, `twin` on `PATH`, `~/.local/bin/twin`, or the
checkout's `target/release/twin`. Any other MCP client runs `twin mcp` itself:

```json
{ "mcpServers": { "twin": { "command": "twin", "args": ["mcp"] } } }
```

With `box` running, try this prompt in your MCP client.

> On the twin named box, open Terminal from the desktop menu, type `uname -a`,
> press Enter and show me a screenshot of the result.

Then something real, with a [macOS image](https://twin.localix.ai/docs/images) installed:

> Create a fresh macOS twin, copy `dist/MyApp.dmg` into it, install the app and go through its first
> launch as a new user. Record the screen, list everything that was unclear or broken, then delete
> the twin.

[Agent setup and MCP tools](https://twin.localix.ai/docs/agents)

<details>
<summary><strong>From source</strong></summary>

With Rust:

```sh
git clone https://github.com/localixai/localix-twin && cd localix-twin
cargo build --release
scripts/sign target/release/twin    # the virtualization entitlement: without it no VM starts
install -d ~/.local/bin && install target/release/twin ~/.local/bin/
```

</details>

## What it does

macOS and Ubuntu run as virtual machines, Android in its emulator and iPhone in Xcode's Simulator.
The picture at the top is one demo app open in a Mac twin and an Android twin, each taken with
`twin screenshot`.

| Feature | What you get |
| --- | --- |
| **Sees** | `twin screenshot` takes one frame as a PNG, or a region of it. Clicks use that picture's pixels, so an agent never converts coordinates. |
| **Steers** | Clicks, drags, the wheel, typing and key chords like `cmd+shift+4`. `twin do` runs a list of steps in one call. |
| **Lets you in** | `twin open` shows a twin in a window on your Mac, and you use it with your own mouse and keyboard. It starts a stopped one first. |
| **Shows itself live** | `twin view` streams a twin's screen as H.264 from the Mac's own encoder and takes your input, for a program that shows it. A still screen costs nothing. |
| **Runs commands** | `twin sh` runs a command line in the guest and streams its output back in milliseconds; `put` and `get` move files and whole folders. |
| **Waits** | `twin wait` returns once the screen has stopped changing, judged from the updates it sends, with no fixed delay. |
| **Records video** | `twin record` writes any twin's screen into an MP4, up to 60 frames a second: a Mac at full Retina size from inside, Linux, Android, iPhone and Windows from their screen. `--camera` adds a second cut that zooms in where something is clicked or typed. |
| **Styles it** | A profile sets the theme, accent, wallpaper, Dock, display and packages, so screenshots look clean. `twin style plan` shows the steps first. |
| **Keeps count** | `twin list` and `twin show` give every twin's state, image, size, IP address and uptime. |

A held 2048x1536 frame becomes a screenshot in under 60 ms, and a click reaches the screen in
under 20 ms. [`bench/budgets.json`](bench/budgets.json) holds the release build to those budgets,
and `twin bench` measures them.

## The command line

```sh
twin create work --from tahoe            # an instant copy-on-write clone of the image
twin create box --os linux               # or: the newest image of an OS
twin up work --wait                      # answers once macOS inside is up, in about 4 s
twin screenshot work --max 1200          # prints the PNG's path
twin click work 412 230                  # in that screenshot's pixels
twin type work "hello" && twin key work cmd+s
twin sh work -- 'cd ~/app && npm test'   # output as it comes, the command's exit code
twin record start work --to ~/Movies     # the screen as video
twin record stop work                    # ends the video and prints its path
twin down work                           # shuts macOS down inside, about 6 s
twin rm work                             # the twin and its disk
twin doctor                              # what an update or a deleted file left wrong
```

Every command takes `--json` and then prints exactly one JSON value. A failure carries a code
(`unreachable`, `timeout`, `not_found`…) and an exit code. `twin help` lists every command, and
[Commands](https://twin.localix.ai/docs/commands) explains each one.

## Example: a macOS runner for GitHub Actions

A twin is a clean Mac for one CI job: it is up in about 4 seconds (a second one beside it
boots, in 14 to 28 s: [Limits](https://twin.localix.ai/docs/limits)), with Xcode's command line
tools, Homebrew, Node, Bun and Python already in it, and it is thrown away after the job with
whatever the job left behind. With `gh` signed in on the host:

```sh
repo=OWNER/REPO

# 1. A fresh twin
twin create ci --from tahoe && twin up ci --wait

# 2. GitHub's runner inside it
twin sh ci -- 'mkdir ~/runner && cd ~/runner && curl -fsSL \
  https://github.com/actions/runner/releases/download/v2.338.2/actions-runner-osx-arm64-2.338.2.tar.gz | tar xz'

# 3. Registered for one job; the token goes in on standard input
gh api -X POST repos/$repo/actions/runners/registration-token --jq .token |
  twin sh ci -- "cd ~/runner && ./config.sh --unattended --ephemeral \
    --url https://github.com/$repo --name ci --labels twin --token \"\$(cat)\""

# 4. Take the job, then throw the twin away
twin sh ci -- 'cd ~/runner && ./run.sh'
twin rm ci
```

A workflow sends a job there with `runs-on: [self-hosted, macOS, twin]`.

- The registration token never sits on a command line.
- `--ephemeral` registers the runner for one job: when `run.sh` returns, GitHub has already
  removed it. Run the same lines in a loop for the next job.
- Apple allows two macOS VMs at a time on one Mac, so one Mac runs at most two such runners.

## For agents

`twin mcp` speaks MCP on stdio, with a tool for each command an agent needs; images are made in a
terminal. `twin_screenshot` returns the image itself, so the agent sees it in the same turn. The
plugin adds three skills: driving a twin, styling one for pictures, and recording a demo with the
live camera. See [Agents](https://twin.localix.ai/docs/agents).

## How it works

```mermaid
flowchart LR
  you["You or an agent"] --> twin["twin<br/>CLI · MCP"]
  twin -->|"VNC: screen, clicks, keys"| vm["macOS or Linux twin<br/>Virtualization framework"]
  twin -->|"vsock: commands, files, video"| agent["twin's agent<br/>in the guest"]
  agent --- vm
  twin -->|"VNC from gRPC"| android["Android twin<br/>Android's emulator"]
  twin -->|"VNC from the Simulator"| iphone["iPhone twin<br/>Xcode's iOS Simulator"]
```

`twin` runs each macOS or Linux twin with Apple's Virtualization framework, as a copy-on-write
clone of one image. An Android twin is a copy-on-write clone of a device of Android's emulator,
and an iPhone twin a device of Xcode's iOS Simulator; twin serves both screens as VNC too, so every
screen command is the same. Screen work (screenshots, clicks, typing) goes through the VM's own VNC server from the
host, so it needs no permissions anywhere. Commands, files and video go to twin's agent in the
guest over a virtual socket, with no window and no typing on its screen. `twin attach` drives a
machine somebody else runs: a VM in UTM or Parallels, a cloud Mac, a Linux box with a VNC server.
The rest is in [How it works](https://twin.localix.ai/docs/how-it-works).

Any other OS is driven by its screen. Windows, for one: run it in a VM with a VNC server and
`twin attach win --screen vnc://...`; screenshots, clicks, typing and waits work as on any
twin, recording included. [Windows by its screen](https://twin.localix.ai/docs/windows) shows a Windows 11 on Arm VM under QEMU on this Mac.

## Documentation

| Doc | What it covers |
| --- | --- |
| [Getting started](https://twin.localix.ai/docs/getting-started) | From the one-line install to a first screenshot |
| [Images](https://twin.localix.ai/docs/images) | What the one image holds, turning a service back on, sizes, bare macOS |
| [Commands](https://twin.localix.ai/docs/commands) | Every command, its flags and its exit codes |
| [Agents](https://twin.localix.ai/docs/agents) | The MCP server and the Claude Code plugin |
| [How it works](https://twin.localix.ai/docs/how-it-works) | The engine, the screen, the agent and how a twin stops |
| [Android](https://twin.localix.ai/docs/android) | Android twins: what a device needs, what works, suspend and resume |
| [iPhone](https://twin.localix.ai/docs/ios) | iPhone twins: Xcode's Simulator, taps, keys and what has no agent |
| [Windows by its screen](https://twin.localix.ai/docs/windows) | A Windows 11 on Arm VM under QEMU, attached by its screen |
| [Limits](https://twin.localix.ai/docs/limits) | What it needs, what it costs, what it does not do yet |
| [Contract](docs/CONTRACT.md) | Every behaviour with its id; the acceptance tests are written against it |
| [Changelog](CHANGELOG.md) | What changed in each release |

## FAQ

<details>
<summary><strong>What is in the image?</strong></summary>

The newest macOS for your Mac, from Apple, set up with nobody at the screen: the user `twin`
logged in, twin's agent with its permissions, Xcode's command line tools, Homebrew, git, Node with
npm and pnpm, Bun, Python with uv, jq, ripgrep, fd and gh. It uses the dark theme, never sleeps,
takes no automatic updates and shows no banners. Siri, Spotlight indexing, Apple Intelligence and
other services nobody at the screen uses are off; a style profile turns one back on for a twin
that needs it (`{"services": ["spotlight"]}`). See [Images](https://twin.localix.ai/docs/images).

</details>

<details>
<summary><strong>How much of my Mac does a twin take?</strong></summary>

A macOS twin takes about its memory plus 1.5 GB for as long as it runs: 4096 MiB by default, or
`--memory` on `create`. A Linux twin takes what it uses: a fresh Ubuntu desktop held about 0.8 GB
on an Apple M5, and four started together were ready in 4 seconds. A clone's disk takes no space
until it changes. Apple allows two macOS VMs at a time on one Mac. See [Limits](https://twin.localix.ai/docs/limits).

</details>

<details>
<summary><strong>Is it safe to keep secrets in a twin?</strong></summary>

No. The guest's user is `twin` with the password `twin` and `sudo` without a password. A twin is a
machine to throw away.

</details>

<details>
<summary><strong>What needs permissions inside the guest?</strong></summary>

Nothing on the screen does: `screenshot`, `click`, `type`, `key`, `scroll`, `drag` and `wait` go
through the VM's display from the host. Inside the guest, AppleScript that drives other apps
needs Automation, and a picture taken with `screencapture` needs Screen Recording. The image allows
all of them for an agent signed as `ai.localix.twin`; `twin permissions <twin>` says what it has.

macOS 15 and later also ask, at a program's first capture and every 30 days, whether `twin` may
"bypass the system private window picker", and synthetic clicks cannot answer that. twin writes
the answer onto a twin's disk when it starts it cold, so the question never comes. A twin started
by a `twin` older than 0.1.0, and running since, has no answer yet: `twin permissions` then says
`screen capture without the picker: not approved`, and `twin down <twin>`, then `twin up <twin>`,
approves it.

</details>

<details>
<summary><strong>Can it run Linux?</strong></summary>

Yes: `twin create box --os linux` makes Ubuntu 24.04 with an Xfce desktop the first time, in
about 45 seconds, and every twin of it shows its desktop in about 4. Commands, files
and styles work as on macOS. See [Images](https://twin.localix.ai/docs/images#linux).

</details>

<details>
<summary><strong>And Android? iPhone?</strong></summary>

Android, yes: `twin setup android --accept-licenses` brings Google's emulator and Android 16, with
no Android Studio. `twin create phone --os android` copies that phone, or your newest Android Studio
device if you have one, and `twin up` starts its emulator with no window. Taps, swipes, typing,
keys, screenshots and waits work as on any twin, and `twin sh` runs in the device's shell. A
suspended one comes back in about 2 seconds. See [Android](https://twin.localix.ai/docs/android).

iPhone too: `twin create phone --os ios` makes a device of Xcode's iOS Simulator in the twin's own
set, and `twin up` boots it with no Simulator window. Taps, swipes, typing, the home button,
screenshots and waits work; it runs no agent, so there is no `twin sh` in it. See
[iPhone](https://twin.localix.ai/docs/ios).

</details>

<details>
<summary><strong>And Windows?</strong></summary>

By its screen. twin does not install Windows or run an agent in it: you run Windows in a VM with a
VNC server (Windows 11 on Arm under QEMU on this Mac is one way), and `twin attach` gives you and
your agent screenshots, clicks, typing, keys and waits. Commands and files go over
Windows' own SSH server. [Windows by its screen](https://twin.localix.ai/docs/windows) walks
through it; an agent can do the Windows Setup clicks itself once the machine is started.

</details>

## Support

localix-twin is free and made by a small lab without investors. If it saves you time, you can
[buy us a coffee](https://buymeacoffee.com/localix).

Questions, ideas and what you built: [r/LocalixLab](https://www.reddit.com/r/LocalixLab/) on Reddit. Bugs:
[open an issue](https://github.com/localixai/localix-twin/issues). A security problem: privately, as
[SECURITY.md](SECURITY.md) says, never in a public issue.

## Contributing

Start with [AGENTS.md](AGENTS.md): the layers, the rules and the checks, each with its id.
[CONTRIBUTING.md](CONTRIBUTING.md) has how to build it, test it and send a change.

## License

[MIT](LICENSE).

<p align="center">
  <sub>Made by <a href="https://localix.ai">Localix Lab</a> · Exploring what's next, and making it.</sub>
</p>
