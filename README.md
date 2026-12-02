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

On a Mac with Apple silicon, with Rust:

```bash
git clone https://github.com/localixai/localix-twin
cd localix-twin
cargo build --release
scripts/sign target/release/twin          # the virtualization entitlement: without it no VM starts
install -d ~/.local/bin && install target/release/twin ~/.local/bin/   # anywhere on PATH
twin version
```

Then the image, once (about 30 minutes, most of it Apple's download), and a twin of it:

```bash
twin image install tahoe                  # macOS from Apple, made ready with nobody at the screen
twin create work --from tahoe && twin up work --wait
twin screenshot work                      # prints the PNG's path
```

In Claude Code:

```bash
claude plugin marketplace add localixai/localix-twin
claude plugin install localix-twin@localix-twin
```

The plugin starts `twin mcp` from `$TWIN_BIN`, `twin` on PATH, or the checkout's
`target/release/twin`. Any MCP client starts the server with `twin mcp`; a client of the Agent
Plugins core reads `plugin.json` and `mcp.json` from `plugin/`.

## What it does

- **Sees.** `twin screenshot` takes one frame as a PNG, at most 1568 pixels on its longer side by
  default, or a region of it to look closer. Clicks, and regions, go in the last full picture's
  pixels, so an agent never converts coordinates; each click says which space it read.
- **Steers.** Clicks, double clicks, right clicks, wheel, drags, text typed as a US keyboard types
  it (Shift held where it is needed), chords like `cmd+shift+4`.
- **Moves like a person, for a demo.** `--glide ms` carries the pointer there along an eased
  path, a step every sixtieth of a second; `type --cps n` types at a person's pace, a little
  slower after a space. `twin do` runs a list of moves, clicks, typing, waits and shots in one
  call.
- **Records video.** `twin record start mac --to ~/Movies` writes the twin's screen into a new
  MP4 in that folder on this Mac, at its full Retina size and up to 60 frames a second, growing
  as it records, so a recording cut off still plays; `twin record stop mac` closes it.
- **Films it with a live camera.** `--camera` on `record start` (or `twin record camera` on a
  recording, as often as you like) makes a second video beside it: the camera comes in where
  something is clicked or typed, follows the pointer and goes back out when things are quiet,
  in 16:9, 9:16 or 1:1. What `twin` did on the screen is kept beside the video, so the camera
  is decided from that and never from guessing; the recording itself stays as it was. It holds
  still over clicks close together and cuts the dead time where nothing happens. Presets
  cut a short, a demo or a square from one take, `--from`/`--to` keep a part, and
  `twin record sheet` shows a video's frames in one picture to check it.
- **Waits for the screen, not for a timer.** `twin wait` returns once nothing on the screen has
  changed for the idle time, from the updates the screen sends.
- **Keeps count.** `twin list` shows every twin with its state (ready, or still booting), image,
  size, IP address and uptime; `twin show` gives one in full, down to its disk, process and saved
  state. An agent gets the same through `twin_list` and `twin_show`, and makes, starts, stops and
  removes twins with the other tools.
- **Runs things inside.** With `twin guest serve` running in the twin, `twin exec`, `put` and `get`
  run programs and move files or whole directories (an app keeps its signature), with exit codes
  and timeouts. `twin permissions` says what the agent may do on the twin's screen before a script
  finds out the hard way.
- **Styles it.** A profile sets dark or light, the accent, a solid or image wallpaper, the dock,
  desktop icons, the menu bar clock, the display mode (in points, at 2x where the display has it),
  packages, files and setup programs. `twin create --display 3024x1964` gives a twin a laptop's
  Retina display.
  `twin style plan` shows the steps first; every step is a program and its arguments, never a
  shell string built from the profile.
- **Stays fast.** A screenshot of a held 2048x1536 frame encodes in well under 60 ms; a click
  reaches the screen in under a millisecond on the same machine. `twin bench` measures both.

## The command line

```bash
twin create work --from tahoe           # an instant copy-on-write clone of the image
twin up work --wait                     # answers once macOS inside is up
twin list                               # every twin: state, image, size, IP, uptime
twin show work                          # one twin in full
twin attach mac --screen vnc://:secret@127.0.0.1:5900 --agent tcp://127.0.0.1:7000
twin screenshot mac --max 1200          # prints the PNG's path
twin click mac 412 230                  # in that screenshot's pixels
twin type mac "hello"
twin key mac cmd+t
twin wait mac --idle 500
twin move mac 900 600 --glide 800       # eased, over 800 ms
twin type mac "hello" --cps 14          # at a person's pace
twin do mac steps.json                  # many steps in one call
twin record start work --to ~/Movies    # the screen as video into that folder
twin record stop work                   # answers once the file is whole
twin record camera ~/Movies/work-*.mp4 --preset short  # the live camera's film, vertical
twin record sheet ~/Movies/work-*-camera.mp4            # its frames in one PNG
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
itself, so the agent sees it in the same turn. The plugin adds three skills: driving a twin,
styling one for pictures, and recording a demo with the live camera (step templates included).

## Engines

A twin's engine is a strategy. `vz` runs macOS VMs on this Mac with Apple's Virtualization
framework, no other tool needed:

```sh
twin image install tahoe       # the newest macOS for this Mac, from Apple, made ready (see Images)
twin create t1 --from tahoe    # a copy-on-write clone: instant, takes no space until it changes
twin up t1                     # headless; its screen and agent are ready for the commands above
twin down t1 --suspend         # saved, to resume where it was
```

Commands go to the twin through its agent, with no window and no typing on its screen. `twin
sh` runs a command line in the guest's shell and streams its output back, in a few milliseconds:

```sh
twin sh t1 -- 'cd ~/app && npm test'      # output as it comes, the command's exit code
cat data.csv | twin sh t1 -- 'wc -l'       # standard input goes through
twin sh t1 --sudo -- 'pmset -g'          # as root
twin put t1 build.zip /tmp/build.zip       # files in and out
```

### Images

There is one image, and every twin starts from it. `twin image install tahoe` downloads macOS from
Apple and makes it ready with nobody at the screen:

- the user `twin` (password `twin`, sudo without one), logged in by itself, Setup Assistant done;
- twin's agent starting at login, allowed Accessibility, Screen Recording and Automation;
- dark, the lab's wallpaper, no sleep, no automatic updates, no banners or badges, a Retina 3024x1964
  display (1512x982 points at 2x), 4096 MiB;
- Xcode's command line tools, Homebrew, git, Node with npm and pnpm, Bun, Python with uv, jq,
  ripgrep, fd and gh;
- off: Siri, Spotlight indexing, widgets, Home, calls, photo and media analysis, suggestions,
  Apple Intelligence and Time Machine, which nobody at the screen uses.

Before it is kept, the machine boots once more until its desktop is drawn, so a clone's first boot
shows the desktop as soon as its agent answers. A twin that needs one of the services back turns it
on with a style profile, `{"services": ["spotlight"]}` (also `siri`, `photos`, `widgets`,
`suggestions`, `home`, `calls`, `intelligence`, `timeMachine`), not with a second image.

```sh
twin create work --from tahoe && twin up work --wait  # back once its shell runs, about 17 s
twin create big --from tahoe --cpus 6 --memory 8192   # another size, same disk
```

`twin image install tahoe --bare` keeps macOS as Apple installs it, at Setup Assistant;
`twin image prepare <name> --from <bare>` makes the ready image from such a one (about 8 minutes)
and leaves it as it was, so the 18 GB download is needed once. The steps are the scripts in
`images/macos/` (`seed.sh` as root at the first boot, then `golden.sh`, `lean.sh`, `dev.sh`),
carried inside `twin`; they also run by hand through the agent on a machine set up some other
way. A script goes in as a file: fed through standard input (`sh -s`), the first program in it
that reads standard input, as `brew install` does, would eat the rest of the script.

A twin takes about its memory plus 1.5 GB of the host for as long as it runs, and gives none
back: 4096 MiB (the default) is enough for most work. Spotlight indexing is off, so `mdfind`
finds nothing until a profile turns it on. Stop a twin with `twin down`:
`--force` pulls the plug, and a macOS guest stopped so boots several times slower the next time.

The guest's user is `twin` with the password `twin` and sudo without a password: a twin is a
machine to throw away, not to keep secrets in.

What needs the guest's own permissions, and what does not: `twin screenshot`, `click`, `type`,
`key`, `scroll`, `drag` and `wait` go through the machine's screen from the host and need none.
Inside the guest, AppleScript that drives other apps needs Automation (System Events, Finder),
keystrokes and clicks sent by such scripts need Accessibility, and a picture taken inside
(`screencapture`) needs Screen Recording. The image allows all of them for any agent
signed as `ai.localix.twin`, so a new build of the agent keeps them; `twin permissions <twin>`
says what the agent has. A newer agent goes into a guest signed so
(`codesign --force -s - -i ai.localix.twin twin`, then `twin put` to `/usr/local/bin/twin`); signed
any other way, it starts with none of them.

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
