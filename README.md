<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo.svg">
    <img src="assets/logo-light.svg" width="72" height="72" alt="localix-twin">
  </picture>
</p>

<h1 align="center">localix-twin</h1>

<p align="center">
  <strong>A second computer for your agent, or for you</strong>
</p>

<p align="center">
  A twin is a machine you can see, click, type into and run commands in, without touching your own screen. Attach one that already runs, style it for a clean picture, drive it, throw it away. One binary, <code>twin</code>: a command line, an MCP server for any agent, and a plugin.
</p>


<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-black" alt="MIT License"></a>
  <img src="https://img.shields.io/badge/Apple%20silicon%20%C2%B7%20Linux-black" alt="Apple silicon and Linux">
  <a href="https://buymeacoffee.com/localix"><img src="https://img.shields.io/badge/Buy%20us%20a%20coffee-black?logo=buymeacoffee&logoColor=white" alt="Buy us a coffee"></a>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#what-it-does">What it does</a> ·
  <a href="#the-command-line">Command line</a> ·
  <a href="#for-agents">For agents</a> ·
  <a href="docs/CONTRACT.md">Contract</a> ·
  <a href="CHANGELOG.md">Changelog</a> ·
  <a href="https://twin.localix.ai">twin.localix.ai</a>
</p>

<p align="center">
  <img src="assets/shot-dark.png" width="860" alt="A twin running macOS with the lab's dark wallpaper and a note open in TextEdit, pictured from the host by twin screenshot">
</p>

An agent that checks a desktop app on your own screen takes your focus, needs your permissions,
and pictures whatever window happens to be in front. A twin has its own display. The agent looks
at it through VNC, so it needs no Screen Recording or Accessibility rights on your Mac, and you
keep working while it clicks.

## Install

Build it (Rust, Apple silicon or Linux):

```bash
git clone https://github.com/localixai/localix-twin
cd localix-twin
cargo build --release
cp target/release/twin ~/.local/bin/   # or anywhere on PATH
```

In Claude Code:

```bash
/plugin install localix-twin --marketplace localixai/localix-twin
```

Any MCP client starts the server with `twin mcp`. A client of the Agent Plugins core reads
`plugin.json` and `mcp.json` from this folder.

## What it does

- **Sees.** `twin screenshot` takes one frame as a PNG, at most 1568 pixels on its longer side by
  default, or a region of it. Clicks then go in that picture's pixels, so an agent never converts
  coordinates.
- **Steers.** Clicks, double clicks, right clicks, wheel, drags, text typed as a US keyboard types
  it (Shift held where it is needed), chords like `cmd+shift+4`.
- **Waits for the screen, not for a timer.** `twin wait` returns once nothing on the screen has
  changed for the idle time, from the updates the screen sends.
- **Keeps count.** `twin list` shows every twin with its state (ready, or still booting), image,
  size, IP address and uptime; `twin show` gives one in full, down to its disk, process and saved
  state. An agent gets the same through `twin_list` and `twin_show`, and makes, starts, stops and
  removes twins with the other tools.
- **Runs things inside.** With `twin guest serve` running in the twin, `twin exec`, `put` and `get`
  run programs and move files, with exit codes and timeouts.
- **Styles it.** A profile sets dark or light, the accent, a solid or image wallpaper, the dock,
  desktop icons, the menu bar clock, the display mode, packages, files and setup programs.
  `twin style plan` shows the steps first; every step is a program and its arguments, never a
  shell string built from the profile.
- **Stays fast.** A screenshot of a held 2048x1536 frame encodes in well under 60 ms; a click
  reaches the screen in under a millisecond on the same machine. `twin bench` measures both.

## The command line

```bash
twin create work --from tahoe-dev       # an instant copy-on-write clone of an image
twin up work --wait                     # answers once macOS inside is up
twin list                               # every twin: state, image, size, IP, uptime
twin show work                          # one twin in full
twin attach mac --screen vnc://:secret@127.0.0.1:5900 --agent tcp://127.0.0.1:7000
twin screenshot mac --max 1200          # prints the PNG's path
twin click mac 412 230                  # in that screenshot's pixels
twin type mac "hello"
twin key mac cmd+t
twin wait mac --idle 500
twin exec mac -- sw_vers
twin style plan look.json --os macos
twin style apply mac look.json
```

`twin help` lists every command. Every command takes `--json` and then prints exactly one JSON
value; failures carry a code
(`unreachable`, `auth`, `timeout`, `not_found`...) and an exit code. All of it is in
[docs/CONTRACT.md](docs/CONTRACT.md).

## For agents

`twin mcp` speaks MCP on stdio with one tool per command: `twin_screenshot` answers with the image
itself, so the agent sees it in the same turn. The plugin adds two skills: driving a twin, and
styling one for pictures.

## Engines

A twin's engine is a strategy. `vz` runs macOS VMs on this Mac with Apple's Virtualization
framework, no other tool needed:

```sh
twin image install base        # the newest macOS for this Mac, from Apple (an 18 GB download, removed after)
twin create t1 --from base     # a copy-on-write clone: instant, takes no space until it changes
twin up t1                     # headless; its screen and agent are ready for the commands above
twin down t1 --suspend         # saved, to resume where it was
```

Commands go to the twin through its agent, with no window and no typing on its screen. `twin
sh` runs a command line in the guest's shell and streams its output back, in a few milliseconds:

```sh
twin sh t1 -- 'cd ~/app && npm test'      # output as it comes, the command's exit code
cat data.csv | twin sh t1 -- 'wc -l'       # standard input goes through
twin sh t1 --sudo -- 'softwareupdate -l'   # as root
twin put t1 build.zip /tmp/build.zip       # files in and out
```

### Images

`images/macos/` holds the steps from a fresh install to a ready image, run through the agent:

```sh
twin image install base && twin create prep --from base && twin up prep
# once by hand, on the screen (twin screenshot, click, type): Setup Assistant with the user
# twin, password twin, no Apple ID; then images/macos/seed.sh as root, beside a twin binary
# (shared with --share), which puts the agent in place: from here on, no screen
twin put prep images/macos/golden.sh /tmp/golden.sh && twin sh prep -- 'sh /tmp/golden.sh'
twin down prep && twin image make golden --from prep  # no sleep, updates, key repeat; dark
twin up prep && twin put prep images/macos/dev.sh /tmp/dev.sh
twin sh prep --timeout 3600000 -- 'sh /tmp/dev.sh'
twin down prep && twin image make dev --from prep     # Homebrew, git, Node, pnpm, Bun, Python, uv
twin up prep && twin put prep images/macos/lean.sh /tmp/lean.sh && twin sh prep -- 'sh /tmp/lean.sh'
twin down prep && twin image make lean --from prep    # nothing nobody at the screen uses
```

A script goes in as a file: fed through standard input (`sh -s`), the first program in it that
reads standard input, as `brew install` does, would eat the rest of the script.

```sh
twin create work --from dev && twin up work --wait  # back once its shell runs, about 20 s
twin create big --from dev --cpus 6 --memory 8192   # another size, same disk
```

A twin takes about its memory plus 1.5 GB of the host for as long as it runs, and gives none
back: 4096 MiB (the default) is enough for most work. `images/macos/lean.sh`, after `golden.sh`,
turns off what a machine with nobody at it never uses (Siri, Spotlight indexing, widgets, photo
analysis, suggestions); `mdfind` finds nothing in such a guest. Stop a twin with `twin down`:
`--force` pulls the plug, and a macOS guest stopped so boots several times slower the next time.

The guest's user is `twin` with the password `twin` and sudo without a password: a twin is a
machine to throw away, not to keep secrets in.

`twin` needs the virtualization entitlement to run VMs: `scripts/sign target/release/twin` after a
build. Apple allows two macOS VMs at a time on one Mac.

`attach` reaches a machine somebody else runs (a VM in UTM or Parallels with VNC on, a cloud Mac,
a Linux box with a VNC server). Linux guests on `vz` come next.

## Support

localix-twin is free and made by a small lab without investors. If it saves you time, you can
[buy us a coffee](https://buymeacoffee.com/localix).

## Contributing

Start with [AGENTS.md](AGENTS.md): the layers, the rules and the checks, each with its id.

## License

MIT, [LICENSE](LICENSE).
