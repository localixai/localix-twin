# localix-twin: the contract (0.1)

localix-twin gives an agent, or a person, a disposable twin of a computer: a virtual machine it can
start in seconds, see, click, type into, run commands in, style for a clean picture, and throw away.
It is one program, `twin`, usable from a shell, as an MCP server for any agent, and as a plugin for
Claude Code and for every client of the Agent Plugins core.

This file is binding. Tests are written against it; where the code and this file disagree, the
code is wrong. Every observable behaviour below has an id (`T<n>`).

## 1. Words

- **Twin**: a named machine `twin` manages. Its name matches `^[a-z0-9][a-z0-9-]{0,62}$`.
- **Engine**: the strategy that gives a twin its life: `vz` (Apple's Virtualization framework, this
  Mac), `qemu` (QEMU on Apple's Hypervisor framework, this Mac, for a guest `vz` cannot run: Windows,
  §11) or `attach` (a machine somebody else runs, reached by its endpoints). More engines come later
  (`T1`); nothing outside the engine's own module names a concrete engine.
- **Guest OS**: `macos`, `linux` or `windows`. Behaviour that depends on it (styling commands, paths, the
  machine the `vz` engine builds, how an image is installed and prepared) is chosen by the OS
  strategy, never by `if` chains spread through the code. An image's bundle says its OS (its
  platform: a Mac's hardware model and identifier, a Linux machine or a Windows one), and a twin made
  from it takes that OS. The OS picks the engine an image runs on: macOS and Linux `vz`, Windows
  `qemu`.
- **Screen**: the twin's display, reached over RFB (VNC). **Agent**: `twin guest`, running inside
  the twin, which runs commands and moves files for the host.

## 2. Home and records

- **T2** The home is `$TWIN_HOME`, else `~/.localix-twin`. `twin` creates it on first use.
- **T3** Each twin is the directory `$TWIN_HOME/twins/<name>/` holding `twin.json`:

  ```json
  { "version": 1, "name": "demo", "engine": "attach", "os": "macos",
    "screen": "vnc://:secret@127.0.0.1:5900", "agent": "tcp://127.0.0.1:7000" }
  ```

  A `vz` twin also holds the bundle (`config.json`, `disk.img`, `nvram.bin`) in the layout Tart
  writes, so an existing Tart VM directory can be imported (`T12`). Fields a version does not know
  are an error, never ignored.
- **T4** Two `twin` processes never corrupt a record: writes go to a temporary file and are renamed
  into place.

## 3. The command line

Every command takes `--json`: then stdout holds exactly one JSON value and nothing else, and a
failure is `{"error":{"code":"<code>","message":"..."}}` on stdout with a non-zero exit. Without
`--json` the output is for people. Exit codes: 0 success, 1 the operation failed, 2 usage error
(unknown command or flag, bad value), 3 the twin does not exist, 4 a timeout.

Error codes: `usage`, `not_found`, `exists`, `invalid_name`, `unreachable` (an endpoint does not
answer), `auth` (the screen refused the password), `timeout`, `engine` (the engine failed), `guest`
(the agent answered with a failure), `unsupported` (this engine or OS cannot do it).

| Id | Command | Does |
| --- | --- | --- |
| T5 | `twin attach <name> --screen <vnc-url> [--agent <url>] [--os macos\|linux\|windows]` | Records a twin of the `attach` engine. `os` defaults to `macos`. An existing name is `exists`. |
| T6 | `twin list` | Every twin: `[{name, engine, os, screen, agent, state, machine?}]`, sorted by name (T40). `state` is `running`, `stopped` or `unknown`. Without `--json`, a table with a header: name, state, engine, OS, image, CPUs, memory, disk size, IP address, uptime; `-` where a fact is unknown. |
| T7 | `twin show <name>` | The record, its state and its machine (T40). Without `--json`, a card of one fact a line. |
| T8 | `twin rm <name>` | Removes the record (and for `vz`, stops the VM and deletes its clone). |
| T9 | `twin screenshot <name> [-o file] [--scale f] [--max n] [--region x,y,w,h] [--space shot\|screen]` | One frame as PNG. With `--json`: `{path, width, height, screenWidth, screenHeight, scale, region {x,y,w,h}, ms}`, `region` in screen pixels; without `-o` the PNG goes to a file in the twin's directory and its path is printed. `--max n` scales so the longer side is at most `n` (default 1568); `--scale` wins over `--max`. `--region` is read in the same space as a click (T10): by default the last full screenshot's pixels, with `--space screen` screen pixels; it is cut before scaling. A shot with `--region` is a picture to look at and never becomes the click space; only a full shot does. |
| T10 | `twin click <name> <x> <y> [--button left\|right\|middle] [--double] [--space screen\|shot]` | Moves the pointer and clicks. `--space shot` (default) reads `x y` in the last full screenshot's pixels (T9) and maps them through its scale to screen pixels; with no screenshot yet they are screen pixels. `screen` takes screen pixels. A last screenshot of a screen of another size (its resolution changed since) is not used: `usage`, asking for a new screenshot. The answer is `{x, y, space}`: the screen pixel pressed and the space the coordinates were read in (`shot`, or `screen`, also when no shot was there). `scroll` and `drag` read their points the same way. |
| T11 | `twin type <name> <text>` | Types the text, Unicode included: characters that need Shift on a US layout are sent with Shift held; `\n` is Return, `\t` is Tab. |
| T13 | `twin key <name> <combo>` | A key or chord: `return`, `escape`, `tab`, `space`, `delete`, `up`, `f5`, `cmd+t`, `cmd+shift+4`, `ctrl+c`, `alt+left`. Modifiers: `cmd`, `ctrl`, `alt` (`option`), `shift`. Unknown names are `usage`. |
| T14 | `twin scroll <name> <x> <y> <dy> [--dx n]` | Scrolls `dy` notches (negative is up) at the point. |
| T15 | `twin drag <name> <x1> <y1> <x2> <y2>` | Presses at the first point, moves, releases at the second. |
| T16 | `twin wait <name> [--idle ms] [--timeout ms]` | Returns once the screen has not changed for `--idle` (default 500) ms; `timeout` (exit 4) if it keeps changing past `--timeout` (default 10000). Driven by the screen's updates, not by polling the picture. |
| T17 | `twin exec <name> [--timeout ms] [--cwd dir] -- <argv…>` | Runs a program in the twin through its agent. `--json`: `{exit, stdout, stderr, ms}`. Without `--json` the program's stdout and stderr are passed through and `twin` exits with its code. |
| T18 | `twin put <name> <local> <remote>`, `twin get <name> <remote> <local>` | Copies a file in or out through the agent, bytes exact. A directory is copied whole, recursively, to the path named (made when missing): modes, symbolic links and the files an app's code signature covers stay as they are, extended attributes (quarantine among them) are left behind. It travels as a tar stream through `sh` (T38), so the twin needs `tar`. The answer names the path and, for a directory, `"dir": true`. |
| T38 | `twin sh <name> [--cwd dir] [--env K=V,…] [--sudo] [--timeout ms] [--json] -- <command…>` | Runs the words after `--`, joined by spaces, as one command line in the guest's login shell (`zsh -l -c` on macOS, `bash -l -c` on Linux), in `--cwd` or the agent's home. Without `--json` its output passes through as it comes and `twin` exits with its code; standard input that is not a terminal reaches it byte for byte. `--sudo` runs it as root through `sudo -n`. With `--json`: `{exit, stdout, stderr, ms}`. Past `--timeout` it is killed and the answer is `timeout` (exit 4). A host that hangs up (Ctrl+C) kills it and what it started. On the wire (§4): an `sh` request takes its connection; the host sends `{"in":<base64>}` and `{"eof":true}`, the agent `{"id","out"}`, `{"id","err"}` as output comes and `{"id","exit","ms"}` last. |
| T19 | `twin style plan <profile.json> [--os macos\|linux]` | Prints the steps a style profile becomes for that OS, as JSON, changing nothing (§5). |
| T20 | `twin style apply <name> <profile.json>` | Runs those steps in the twin through its agent, in order, stopping at the first failure and naming it. |
| T21 | `twin guest serve --listen <url> [--token-file <path>] [--announce tcp://host:port]` | The agent itself (§4). Runs until killed. |
| T44 | `twin guest display [--set WxH] [--dry-run]` | Run inside a macOS guest (through `exec` or `sh`): the main display's mode and every mode it offers, `{current, modes:[…]}`, each mode `{width, height, pixelWidth, pixelHeight, scale}` in points and pixels, `scale` the backing scale factor (2 on a Retina mode). `--set` picks the mode of those points as T42 says and makes it the display's, answering `{set}`; with `--dry-run` it answers the pick and changes nothing. A size with no mode is `usage`, naming the sizes there are; without a display, `unsupported`. |
| T46 | `twin move <name> <x> <y> [--glide ms] [--space shot\|screen]` | Moves the pointer without pressing. With `--glide`, the pointer travels from where `twin` last put it on this twin (the screen's centre the first time) along a straight line, eased in and out, one step every 1/60 s, arriving after `ms`; without it, at once. `twin click` and `twin drag` take `--glide ms` too: the click glides to its point first; the drag glides to its start with no button, then carries the button to its end over the same `ms`. Answers `{x, y, ms}`, the screen pixel reached and the time it took. The last point is kept per twin, so the next glide starts there. |
| T47 | `twin type <name> <text> [--cps n]` | With `--cps`, the characters go at about `n` a second (1 to 100): each gap is the mean `1/n` s varied by up to a quarter, the same text always the same rhythm, a little longer after a space or punctuation, as a person types. Without it, at once (T11). Answers `{typed, ms}`. |
| T48 | `twin do <name> <steps.json\|->` | Runs a list of steps in one screen session, in order, stopping at the first failure: `{"move":[x,y],"glide"?}`, `{"click":[x,y],"button"?,"double"?,"glide"?}`, `{"drag":[x1,y1,x2,y2],"glide"?}`, `{"scroll":[x,y,dy],"dx"?}`, `{"type":"text","cps"?}`, `{"key":"combo"}`, `{"wait":{"idle"?,"timeout"?}}`, `{"pause":ms}`, `{"screenshot":{"max"?,"o"?}}`; each step may carry `"space"`. A step with no known key, or two, is `usage` before anything runs. Answers `{steps:[{step, ms, …}], ms}`, each step what its command answers; on failure, the error names the step's index and the steps done before it. |
| T49 | `twin record start <name> --to <dir> [--fps n] [--cursor\|--no-cursor] [--clicks] [--codec h264\|hevc] [--camera] [--zoom z] [--aspect a]`, `twin record stop <name>`, `twin record status <name>` | Records the twin's screen as video into a new file in `dir` on this Mac (made when missing), named `<name>-<UTC time>.mp4`. The guest's agent captures the main display at its pixel size, `--fps` (default 60, 1 to 120) at most, the cursor drawn unless `--no-cursor`, encodes it (`h264` unless told) and streams it as fragmented MP4, so the file grows as the recording goes and a recording cut off is still playable. `--clicks` draws a ring where a button goes down. While it records, every pointer event, press and typing `twin` sends to that twin, from any process, is kept on the twin's tape (`record.tape.jsonl` in its folder, there only while a recording runs); when it ends, the tape becomes `<name>-<UTC time>.acts.json` beside the video, the acts timed from the video's first frame, the moment the agent says it was written. `--camera` (or `--zoom`, `--aspect`) also films the video through the live camera (T51) when it ends. `start` returns once the first fragment is written: `{path, pid}`. `stop` ends it and answers once the file is whole: `{path, bytes, ms, frames, acts}`, with `film: {path, bytes, frames, width, height}` when the film was made, or `filmError` when it was asked for and could not be. `status` answers `{recording:false}` or `{recording:true, path, bytes, ms}`. While the screen is still, its last picture is written again twice a second, so the file keeps growing and `start` returns within about two seconds; the video's time starts at its first frame. One recording per twin: a second `start` is `exists`; `stop` with none running is `not_found`. The guest's agent must be the image's (signed `ai.localix.twin`, as `image prepare` installs it), since Screen Recording is allowed to that identity. A guest that cannot capture (Linux, an agent without screen recording, a `attach` twin with no agent) is `unsupported`; the agent's error passes through as `guest`. |
| T53 | `twin up <name> --wait`, `twin record start` | The guest's agent is kept as new as this `twin`: its `ping` answers `protocol` (2 since recording; an agent that does not say is 1). On `up --wait`, once the guest announced itself, and before a recording starts, a `vz` macOS twin whose agent's protocol is lower has it replaced: this `twin`, signed as `ai.localix.twin` (the identity its permissions are granted to, so they stay), is put at `/usr/local/bin/twin` and started again, and the new agent's announcement is awaited as at boot; the service that posts "App Background Activity" is turned off for the next sessions and its alert closed. A runner started by an older `twin` cannot be told to await it: `engine`, saying to stop the twin and start it again. Before a recording starts, the notification alerts on a `vz` macOS guest's screen are closed. A `vz` macOS twin started cold (not resumed) whose disk does not yet approve the agent's screen captures without the picker gets that approval written once (as `image prepare` writes it, T43), so its first recording never asks. |
| T51 | `twin record camera <video> [--preset short\|demo\|square\|screen] [--zoom z] [--aspect source\|16:9\|9:16\|1:1] [--from ms] [--to ms] [--out file] [--keep-pauses] [--codec h264\|hevc]` | Films a recording `twin` made again through a live camera, into `--out`, by default `<video name>-camera.mp4` beside it, replacing an earlier one; the recording itself never changes. The camera is decided from the acts file beside the video and, for typing, from the video's own frames, nothing else, so the same recording always gives the same film: it comes in to `--zoom` (default 1.8, 1 to 4) so that it is in by a press or typing; presses close in time (2.5 s) that one crop holds together with room around them are one shot, filmed from their middle without moving between them; stays in until 1.6 s after the last, follows the pointer once it leaves the middle half of the frame, and goes back out when things are quiet; while text is typed it frames the line the text went into (from frames just before the typing, a moment into it and just after it: the topmost band that kept changing, and in it the leftmost run that did, so a title changed by the first key, results below the line and an icon off at its end are left out; the pointer's own surroundings too), keeping the line in view as it grows; a key or a paste, typing shorter than 100 ms, is not typed text: the camera shows what it changed (from a frame before it and one 0.9 s after), coming only as close as shows all of it, and, when that is wider or taller than any crop, the part where the next press within 3 s will be; where nothing is found the camera stays with the pointer. Unless `--keep-pauses`, dead time is cut: a stretch of at least 1.2 s with no act within 0.5 s before or 0.7 s after it and the screen still (frames every 250 ms that differ in at most 0.04% of their pixels below the menu bar) is cut down to 0.45 s, to 0.7 s at the start and 1.2 s at the end; the parts kept are played one after another, and the camera is decided on the film's own time, so it moves on smoothly across a cut. Every move is eased by a critically damped spring, every crop stays inside the frame, the picture is scaled with a Lanczos filter and sharpened a little as much as it is enlarged. `--preset` names a lens: `short` (9:16, zoom 2.2), `demo` (16:9, 1.8), `square` (1:1, 2.0), `screen` (source, 1.8); `--zoom` and `--aspect` override it. `--aspect` (default `source`) is the film's shape: `source` keeps the screen's at most 1920 wide, `16:9` is 1920×1080, `9:16` 1080×1920, `1:1` 1080×1080. `--from` and `--to` (ms from the video's start) film only that part; `--to` before `--from` is `usage`. Answers `{path, bytes, frames, width, height}`. A video with no acts file beside it is `not_found`; an unknown preset is `usage`; elsewhere than macOS it is `unsupported`. |
| T52 | `twin record sheet <video> [--count n] [--width px] [--out file]` | A contact sheet of any video: `--count` frames (default 12, 1 to 48) spread evenly over it, each `--width` pixels wide (default 320, 120 to 960), four to a row on a near-black ground, written as one PNG to `--out`, by default `<video name>-sheet.png` beside it. Answers `{path, width, height, at}`, `at` the time of each frame in ms, left to right, top to bottom. A video that is not there is `not_found`; a count or width outside its range is `usage`; elsewhere than macOS it is `unsupported`. |
| T22 | `twin mcp` | The MCP server on stdin and stdout (§6). |
| T23 | `twin version` | `{name:"localix-twin", version}`. |
| T43 | `twin image prepare <name> --from <image> [--memory MiB] [--display WxH[@ppi]] [--timeout ms]` | Makes image `name`, the one image every twin starts from, out of a bare install (`image install --bare`: macOS installed, never started), with no hand on the screen: the user `twin` (password `twin`, an administrator, `sudo` without a password), logging in by itself, Setup Assistant done, the agent (this `twin`, signed as `ai.localix.twin`) starting at login, Accessibility, Screen Recording and Automation of System Events and Finder allowed for the agent (T41), then three steps in order, each in one place in `images/macos/` and carried in `twin`: the developer tools (`dev.sh`), the golden settings (`golden.sh`: dark, the lab's wallpaper, no sleep, no automatic updates, no background-item banners), and the services nobody at the screen uses turned off (`lean.sh`, kept in the guest so a style profile can turn one back on, T45). The agent's screen captures are approved without the picker (macOS 15 and later ask "bypass the system private window picker" at a program's first capture and every 30 days; the approval, keyed by the agent's path, is written with every date in 2100). What the tools' install left for a person (the "Software Update Available" item its catalogue scan posted, and the badge it puts on System Settings) is cleared while the machine is stopped, and the user's follow-up store is locked, as macOS scans for updates again about two minutes after every boot whatever its settings say: no twin of the image shows that badge. Last, the machine is started once more and stopped only after its desktop is drawn (the Dock with its icons on the screen), so a clone's first boot shows its desktop as soon as it is ready. The image has 4096 MiB unless `--memory`, and a 3024x1964 display at 254 ppi unless `--display`. The source never changes: a clone is prepared, and `name` exists only once it was ready and stopped clean. Progress goes to stderr, a line a step; `--json` answers `{image, ms}`. A source that was ever started is `usage`; past `--timeout` (default 2700000) it is `timeout` and nothing is left. |
| T41 | `twin permissions <name>` | What the guest's agent may do on its own screen, read and changed by nothing (no prompt): `{accessibility, screenCapture, automation {"com.apple.systemevents", "com.apple.finder"}}`, the first two `true` or `false`, each automation target `allowed`, `denied`, `ask` (never answered: the first use will prompt) or `notRunning` (it cannot be told until the target runs), or `error <status>` for another answer of the OS. A `vz` macOS twin's answer also carries `captureWithoutPicker`, which the host adds: `true` once its disk approves the agent's screen captures without the picker (written as T43 and T53 say, at a cold start by this `twin`), `false` before, when a program's first capture in the guest (the agent's recording, `screencapture` through `sh`) brings up macOS's "bypass the system private window picker" question, which synthetic input cannot answer; stopping the twin and starting it again (`down`, then `up`) approves it. Elsewhere than macOS, `unsupported`. Programs the agent runs (`exec`, `sh`, `style apply`) act with these permissions. Without `--json`, one line each. An agent that does not know the request is `unsupported`. An image keeps what its guest allowed: `image prepare` (T43) allows all of them for any `twin` signed as `ai.localix.twin`, so a new agent build keeps them; `images/macos/permissions.sh` asks for each on the screen in an image made otherwise. |
| T40 | (`list`, `show`) | A twin whose engine runs it on this Mac (`vz`) carries `machine`, each fact present only when known: `image` (what it was made from), `createdAt`, `cpus`, `memoryMib`, `display {width, height, ppi}`, `disk {sizeBytes, allocatedBytes}` (allocated counts the blocks a clone still shares with its image), `mac`, `saved` (a suspended state waits), and while it runs `pid`, `startedAt`, `uptimeS`, `ip` (from the host's DHCP leases), `suspendable` and `ready` (its guest's agent has announced itself; the state reads `running, ready` or `running, booting` in text). Times are seconds since the Unix epoch. Reading them disturbs nothing: no screen session, no wait. An `attach` twin has no `machine`. |
| T54 | `twin image install <name> --os linux [--bare] [--disk GiB] [--cpus n] [--memory MiB] [--display WxH[@ppi]] [--timeout ms]` | A Linux image on the `vz` engine, made unattended in about a minute: Ubuntu's minimal cloud image (24.04 LTS, arm64), pinned to a dated release and checked against its published SHA-256, downloaded into the cache and resumed when cut; its qcow2 is written as a sparse raw disk grown to `--disk` (default 32 GiB). The machine boots through EFI (its variable store made at the first start), with a virtio screen, a USB keyboard and pointer, and the agent on vsock. The first boot reads a NoCloud seed (`images/linux/user-data`, `seed.sh`): the user `twin` (password `twin`, `sudo` without a password), the agent (the `linux-arm64` build of this `twin`) started by systemd, DHCP on any wired card so every clone has its own address, cloud-init off afterwards. Then, without `--bare`, the steps of `images/linux/`, each in one place and carried in `twin`: the desktop (`desktop.sh`: Xfce on X11, LightDM logging `twin` in by itself), the golden settings (`golden.sh`: dark, the lab's wallpaper, no desktop icons, never blank or asleep, no key repeat, no notifications or saved session, no automatic updates, no boot menu or network wait), and `finish.sh` (a new machine identifier at each clone's first boot); last the machine starts once more and stops only once the desktop is drawn. CPUs and memory default to 4 and 4096 MiB, the display to 1280x800 at 96 ppi. Without `--bare` the bare image `<name>-bare` is prepared into `name` and removed, and stays when preparing fails (`twin image prepare <name> --from <name>-bare`, which picks the Linux steps by the source's OS); with `--bare`, `name` is the bare image, the seed done and the agent running. Progress goes to stderr; `--json` answers `{image, os, bare, ms}`. With no agent for `linux-arm64` (`twin-linux-arm64` beside this `twin`, as a release carries it, the checkout's `scripts/guest-linux` build, or `$TWIN_GUEST_LINUX`) it is `engine`, naming those. |
| T55 | `twin create <name> --os macos\|linux\|windows [--from …]`, MCP `twin_create {name, os?, from?}` | The OS an agent asks for. Without `--from`, the twin is made from the newest image of that OS (`image list` shows each image's OS); with neither, `usage`; with no Linux image yet, `ubuntu` is made first (T54), progress on stderr; with no macOS image, `not_found` naming `twin image install`; with no Windows image, `not_found` naming `twin image install windows-11 --os windows` (a download of about 4.5 GB and some 20 minutes are never started unasked). With both, an image of another OS than `--os` is `usage` and nothing is left. The answer is `{created, os, from}`; the record's `os` is the image's, read from its bundle, never assumed. |
| T39 | `twin`, `twin help`, `twin --help`, `twin -h` | Prints the commands, the docs' address, the source and how to support the project (`https://buymeacoffee.com/localix`), exit 0. |
| T12 | `twin image install <name> [--bare] [--ipsw <file>] [--disk GiB] [--cpus n] [--memory MiB] [--display WxH[@ppi]] [--keep-ipsw]`, `twin image make <name> --from <image\|twin\|tart-vm-dir> [--cpus n] [--memory MiB] [--display WxH[@ppi]]`, `twin image list`, `twin image rm <name>`, `twin create <name> --from <image\|twin\|tart-vm-dir> [--cpus n] [--memory MiB] [--display WxH[@ppi]]`, `twin up <name> [--fresh] [--share name=path[:ro],…] [--wait [--timeout ms]]`, `twin down <name> [--suspend\|--force]` | `vz` engine. `image install` makes an image from Apple's restore image: the newest one for this Mac unless `--ipsw` names a file, downloaded into the cache and resumed when cut, and removed once the image is made unless `--keep-ipsw` (a file named with `--ipsw` always stays); CPUs and memory default to 4 and 4096 MiB and are raised to what the image needs; the disk (default 64 GiB) is sparse; progress goes to stderr, and the image exists only once the install finished. Without `--bare` the install is made ready by `image prepare` (T43) into `name`, and the bare install, made as `<name>-bare` on the way, is removed once `name` exists; if preparing fails, the bare install stays as `<name>-bare` so preparing again (`twin image prepare <name> --from <name>-bare`) needs no second download. With `--bare`, `name` is the bare install itself. `create` clones (copy-on-write) with the same machine identifier and a new MAC, and `create` and `image make` take `--cpus` (at least 2) and `--memory` (at least 2048 MiB) for the clone, the source's otherwise (`usage` below); `--display` sets the display in pixels, at 254 pixels per inch unless `@ppi` says otherwise (`usage` for a zero or a malformed size), the source's otherwise; `image install` makes a 3024x1964 display at 254 ppi unless told, a 14-inch laptop's, which macOS shows as 1512x982 points at 2x; a stopped twin gets another display by being cloned with one (`twin create b --from a --display …`); `image list` shows each image's display; `up` starts it headless with its screen and its agent on vsock; with `--wait` it answers once the twin is ready (T57), the first sign of which is the guest's agent announcing itself (a vsock connection to host port 7001 as it starts, which the runner refuses and marks), adds `readyMs`, and fails `timeout` after `--timeout` (default 180000) with no announcement (an agent older than this one never announces); `down` asks the guest's agent to shut down (the power button without one, the plug after 90 s), saves (`--suspend`, a macOS twin only: a Linux one is `unsupported`, as the framework cannot restore its USB pointer) or kills it (`--force`, which costs the next boot: a macOS guest stopped so checks its disk and boots several times slower). On a Mac without the framework, `unsupported`. |

## 4. The agent protocol

- **T24** `twin guest serve` listens on `tcp://host:port` (port 0 picks one and the first line on
  stdout is `listening <url>`), `unix:<path>`, or `vsock:<port>` inside a VM. Each connection
  carries newline-delimited JSON requests and responses; ids match them. With `--token-file` the
  agent answers only a connection whose first line is `{"token":"<hex>"}` with the token that file
  holds, and closes any other unanswered, with nothing in the file too; with `--announce` it
  connects once to that address, writes the line `ready` and reads one line back: a hello there is
  the token, written into the file when it holds none yet (a file that holds one keeps it). A file
  that holds anything but 64 hex digits is `usage`. `ready` (T57) is also a request.
- **T25** Requests: `{"id","op":"exec","argv":[…],"cwd"?,"env"?,"stdin"?,"timeoutMs"?}` →
  `{"id","exit","stdout","stderr","ms"}`; `{"id","op":"put","path","data"}` (base64) →
  `{"id","ok":true}`; `{"id","op":"get","path"}` → `{"id","data"}`; `{"id","op":"ping"}` →
  `{"id","os","arch","version"}`; `{"id","op":"permissions"}` → `{"id","accessibility","screenCapture",
  "automation"}` (T41; the agent never sends `captureWithoutPicker`, as the store it lives in is
  closed to it). A failure is `{"id","error":{"code","message"}}`. A timeout kills
  the program and answers `timeout`. Output over 16 MiB is cut and says so (`"truncated":true`).
- **T26** One connection may carry many requests; requests on different connections run at once.
- **T50** `{"id","op":"record","fps"?,"cursor"?,"codec"?,"clicks"?}` starts capturing the main
  display; the agent answers on that connection with a stream of messages carrying the same id:
  `{"id","first":true}` once its first frame is written (the video's time zero), then
  `{"id","chunk":"<base64>"}`, the fragmented MP4's bytes in order (the first chunk holds its
  header), then one last `{"id","done":true,"frames","ms","bytes","width","height"}`. `{"id","op":"record.stop"}`,
  on any connection, ends the recording in progress and answers `{"id","ok":true}` once the last
  message went out; closing the recording's connection ends it too. A second `record` while one
  runs is `exists`; a guest that cannot capture answers `unsupported`, a capture that fails `guest`.

## 5. Styling

A profile is JSON. Every field is optional; unknown fields are `usage`.

```json
{ "appearance": "dark", "accent": "blue", "wallpaper": { "color": "#1e1e2e" },
  "dock": { "autohide": true, "size": 48 }, "desktopIcons": false, "menuBarClock": false,
  "resolution": { "width": 1920, "height": 1080 }, "packages": ["jq"], "files": [],
  "services": ["spotlight"],
  "run": [["defaults", "write", "com.apple.finder", "AppleShowAllFiles", "-bool", "true"]] }
```

- **T27** `wallpaper` is `{color}` (a `#rrggbb` solid colour, rendered to an image by `twin`) or
  `{path}` (a host image, copied in). `appearance` is `dark` or `light`. `packages` installs with the
  OS's package manager (Homebrew on macOS, apt on Linux).
- **T42** `resolution` is in points. Of the display's modes of that size the HiDPI one (twice the
  pixels each way) wins, then the one of those points with the most pixels, then a mode of those
  pixels; a size the display has no mode for fails and lists the sizes it has. The guest's own
  agent sets it (`twin guest display --set`, T44), so a guest needs no developer tools for it.
- **T45** `services` lists services the ready image turned off (T43) to turn back on in this
  twin: `spotlight` (indexing and its search), `siri`, `photos` (the library and its analysis),
  `widgets`, `suggestions`, `home`, `calls`, `intelligence`, `timeMachine`. An unknown name is
  `usage`. On macOS it is one step, the argv `/usr/local/share/localix-twin/lean.sh on <names…>`
  (the image's own `lean.sh`, T43); the agents among them start from the next login,
  indexing and Time Machine at once. On Linux, `unsupported`.
- **T56** On Linux the steps are for the image's Xfce desktop (T54), run as the logged-in user:
  `packages` with `sudo -n apt-get`, `appearance` the GTK theme (`Adwaita-dark` or `Adwaita`),
  `wallpaper` on each of the four workspaces, `desktopIcons`, and `resolution` in pixels through
  `xrandr` on the screen's output; `accent`, `dock`, `menuBarClock` and `services` are
  `unsupported`.
  On Windows (§11) the steps run as the signed-in user through PowerShell argv: `appearance` (the
  apps' and the system's theme), `wallpaper`, `resolution` in pixels through the agent's `display`
  op (T64), `packages` through `winget`, and `run`; the rest is `unsupported`.
- **T28** `style plan` output is `{"os", "steps":[{"id","what","argv"|"put"}]}`: deterministic (the
  same profile gives byte-identical output), in a fixed order (files, packages, appearance, accent,
  wallpaper, dock, desktop, clock, resolution, services, run), each step a program and arguments, never a
  shell string built from profile text. A field the OS cannot do is `unsupported`, naming it.

## 6. MCP

- **T29** `twin mcp` speaks MCP over stdio (newline-delimited JSON-RPC 2.0): `initialize` (answers
  `protocolVersion`, `serverInfo {name:"localix-twin", version}`, `capabilities.tools`),
  `tools/list`, `tools/call`, `ping`; notifications get no answer; an unknown method is `-32601`.
- **T30** Tools, each with a JSON Schema for its input: `twin_list`, `twin_show`, `twin_attach`,
  `twin_create`, `twin_up`, `twin_down`, `twin_rm`, `twin_images`, `twin_screenshot`, `twin_click`, `twin_type`, `twin_key`, `twin_scroll`, `twin_drag`,
  `twin_wait`, `twin_exec`, `twin_put`, `twin_get`, `twin_style`, `twin_permissions`, `twin_move`, `twin_do`,
  `twin_record_start`, `twin_record_stop`, `twin_record_status`, `twin_record_camera`,
  `twin_record_sheet` (also answering the sheet as an `image` item). Each takes the same arguments as
  its command (§3), named in camelCase.
- **T31** `twin_screenshot` answers with an `image` content item (`mimeType` `image/png`, base64
  `data`) and a `text` item giving the size and the scale. Coordinates the click, scroll and drag
  tools take, and a screenshot's `region`, are in the last full screenshot's pixels unless `space`
  is `screen` (T9, T10).
- **T32** A failing tool answers `isError: true` with the error code and message as text; it never
  breaks the connection.

## 7. The screen

- **T33** The RFB client speaks RFB 3.8 with VNC authentication (and `None`), asks for 32-bit true
  colour, Raw encoding, and always announces the cursor and desktop-size pseudo-encodings: the
  framework's own VNC server stops the whole VM when a client does not.
- **T34** It keeps the framebuffer up to date from incremental updates and handles a desktop-size
  change. A screenshot of a twin with a live session encodes the frame it holds instead of asking
  for a new full one.

## 8. The plugin

- **T35** The engine comes first; the plugin is its first client, in `plugin/`, a dual package
  (Agent Plugins Extended §18.3): `plugin/.claude-plugin/plugin.json` and `plugin/plugin.json` with
  the same name `localix-twin`, version and description; `plugin/.mcp.json` and `plugin/mcp.json`
  declaring the server `twin` started by `bin/twin-mcp` with paths passed as arguments; skills
  under `plugin/skills/<name>/SKILL.md` using only the portable frontmatter. The repository's
  `.claude-plugin/marketplace.json` lists it with source `./plugin`.
  `claude plugin validate plugin --strict` and `claude plugin validate . --strict` pass.
- **T36** `plugin/bin/twin-mcp` finds the binary (`$TWIN_BIN`, then `twin` on `PATH`, then the
  checkout's `target/release/twin`) and execs `twin mcp`; with none found it prints how to install
  it on stderr and exits 1.

## 9. Speed

- **T37** `bench/budgets.json` holds the budgets the release build meets on an Apple-silicon Mac:
  a screenshot of a held 2048x1536 frame at the default `--max` in under 60 ms, a click round trip
  under 20 ms, applying a full Raw frame of 2048x1536 under 15 ms, `twin list` with 50 twins under
  30 ms. `twin bench` measures them against a local fake screen and prints the results as JSON.

## 10. Ready

- **T57** `twin up <name> --wait` answers only once the twin is *ready*, one meaning for every OS and
  engine: the guest's agent has announced itself (T12, T64); the image's user is signed in on the
  screen; the desktop is drawn (the Dock with its icons on macOS, the panel on Xfce, the taskbar on
  Windows; on macOS the host also sees the Dock on the screen, as T43 says); no system dialog,
  prompt or first-run page is open; and the screen is at the image's scale (200 % on macOS and
  Windows, the image's on Linux: 100 % at 96 ppi, 200 % from 192). The agent says what it sees:
  `{"id","op":"ready","timeoutMs"?}` answers once all of it holds, or once `timeoutMs` passed, with
  `{"id","session","desktop","dialogs":[{"title","owner"}],"scalePercent"}`, so the host asks once
  and waits on that answer, never again and again (LS-EVT-1). The `up` answer adds `readyMs` and
  `ready {session, desktop, dialogs, scalePercent}`. Past `--timeout` a twin with a dialog open is
  not ready: `guest`, naming each dialog by its title and owner; a twin at another scale is
  `guest`, naming both scales; anything else not yet true is `timeout` (exit 4), naming the first
  fact still awaited. An agent that does not know `ready` is `guest`, saying the image's agent is
  older than this `twin`.

## 11. Windows on the `qemu` engine

- **T58** `twin image install <name> --os windows [--lang <bcp47>] [--edition pro|home|education]
  [--key <product key>] [--iso <file>] [--disk GiB] [--cpus n] [--memory MiB] [--display WxH]
  [--bare] [--timeout ms]` makes a Windows 11 image for Arm64 (`windows-11` is the name T55 names)
  on the `qemu` engine, with no person and no agent at the screen. `--lang` is a language tag
  (`en-us`, `de-de`, `pt-br`, `sr-latn-rs`; default the Mac's language when the source has it, else
  `en-us`), `--edition` defaults to `pro`, `--key` is five groups of five letters or digits joined
  by `-`; a malformed value, or any of the four with another `--os`, is `usage` before anything is
  downloaded, and so is an existing `name` `exists`. The sources, in order, each checked before use
  (a mismatch is `engine` and the file is removed):
  1. `--iso`: the person's own Windows 11 Arm64 ISO, used as it is.
  2. Microsoft's Media Creation Tool catalog, `https://go.microsoft.com/fwlink/?LinkId=2156292`, or
     `$TWIN_WINDOWS_CATALOG` (a catalog the person serves, over https or from this Mac's loopback;
     any other address is `engine` before anything is asked). The catalog is a cabinet holding
     `products.xml`, or that file itself. Of its files, the one for Arm64, `--lang` and the consumer
     editions is taken: its URL (`http` or `https`; its digest comes from the catalog), size and
     SHA-1, which is always checked. A language the catalog lacks is `usage` naming the languages
     it has; no Arm64 consumer file is `engine`. The ESD is downloaded into
     `$TWIN_HOME/cache/windows/<sha1>.esd` in several ranges at once and resumed when cut; one
     already there is not downloaded again.
  3. With Microsoft's catalog unreachable (never a catalog of `$TWIN_WINDOWS_CATALOG`) and
     `--lang en-us`, Microsoft's own Arm64 ISO pinned in `twin` with its SHA-256.

  No other server is ever asked. The Arm64 drivers come from the virtio-win release pinned in `twin`
  with its SHA-256, downloaded into the cache once, or from `$TWIN_VIRTIO_WIN`, a virtio-win disc
  the person has, used as it is (as `--iso` is). Without `--key` the edition's generic installation
  key is used and Windows stays unactivated. Defaults: 4 CPUs, 6144 MiB, a 64 GiB sparse disk, a 2560x1600 display at 200 %. The
  programs it runs are found on `PATH`: `qemu-system-aarch64`, `qemu-img` and `wimlib-imagex`; when
  one is missing, `twin` runs `brew install qemu wimlib` itself and says so on stderr (asking for
  the image is the consent); with no `brew` either, `engine`, naming that command. Progress goes to
  stderr, a line a step; `--json` answers `{image, os, bare, ms}`. Without `--bare` the install is
  prepared (T61) as T54 says for Linux (`<name>-bare` on the way, kept when preparing fails); with
  `--bare`, `name` is the install itself, signed in and its agent announced.
- **T59 The install medium.** `twin` writes one disk, never an ISO: an MBR with one FAT32 partition
  (type `0x0C`, at 1 MiB, label `TWINSETUP`), written by `twin` itself, holding the ESD's index 1
  as the tree; indexes 2 and 3 (the latter with `--boot`) as `sources/boot.wim`, uncompressed; the
  ESD itself (cloned, so the cache keeps its own) with every image but the edition asked for deleted
  without recompressing, so it is index 1, kept as `sources/install.esd` when under 4 GiB, else split
  into `sources/install.swm`, `install2.swm`, … each under 4 GiB; `Autounattend.xml` (T60) at the
  root; the drivers Windows Setup needs (viostor, NetKVM) in `$WinPEDriver$`, and all of them
  (NetKVM, viostor, vioserial, Balloon, viogpudo) in `sources/$OEM$/$$/Drivers`; the agent (T64) in
  `sources/$OEM$/$1/Program Files/localix-twin/twin.exe`. The same request makes the same bytes. The
  medium is a removable USB disk second in the boot order, the machine's disk first, so the firmware
  starts Setup from `efi/boot/bootaa64.efi` with no prompt once and never again. Setup runs with
  the framebuffer screen (`ramfb`), as no display driver is there yet. The medium is deleted once the
  image exists or the install failed; the ESD stays in the cache.
- **T60 The answer file** is made by `twin` from the request alone, byte for byte the same for the
  same request, and holds no secret: in windowsPE the LabConfig bypasses (TPM, Secure Boot, RAM,
  CPU), `DynamicUpdate` off, the disk wiped and laid out (EFI 128 MB, MSR 128 MB, Windows on the
  rest), the edition at index 1 of the medium's image, the key, the licence accepted; the
  International-Core component in windowsPE, specialize **and** oobeSystem with `--lang` for the UI,
  system and user locale and the input locale always `0409:00000409` (the screen's keys are US
  keys, T11); in specialize no network requirement for OOBE, no device encryption, no restart after
  a crash, no error reporting or system restore, no hibernation; in oobeSystem
  every OOBE page hidden (online accounts, wireless, EULA, OEM, `ProtectYourPC 3`, network Home),
  the user `twin` (password `twin`, an administrator) signing in by itself for good, and, at that
  first sign-in, in this order: PowerShell's execution policy `RemoteSigned` for the machine,
  Developer Mode on, the display driver installed (`pnputil /add-driver` of viogpudo), the user's
  scale 200 % (`LogPixels` 192, `Win8DpiScaling` 1, held from the next sign-in), no sleep or
  screen-off, Defender's scan excluding the agent's folder and `C:\Users\twin\work`, the agent's
  scheduled task (at the user's sign-in, with the highest rights) and its firewall rule, the task
  started. Setup and OOBE run with the guest's network closed to the outside (`restrict=on`: only
  `twin`'s own forwards reach it), so OOBE downloads nothing and offers no account. The install ends
  when the agent announces itself (T64); past `--timeout` (default 3600000) it is `timeout` and
  nothing is left but the cache.
- **T61 `image prepare` on Windows** runs the steps of `images/windows/`, each in one place and
  carried in `twin`, through the agent with the network open: `golden.ps1` (dark, the lab's
  wallpaper set by policy as an unactivated Windows allows, Windows Update paused to 2035 and no
  restart while a user is signed in, consumer content and suggestions off, Edge's first run off),
  `dev.ps1` (Git and Node through `winget`), `lean.ps1` (search indexing off). Then the twin
  restarts, so the user signs in again and the scale holds, settles until ready (T57),
  `defrag C: /L` gives freed blocks back, and the running machine is saved as the state `ready`
  inside its disk (QMP `stop`, then `savevm ready`). The image exists only once saved; its clones
  start from that state.
- **T62 The `qemu` engine.** An image is `$TWIN_HOME/images/<name>/` holding `vm.json` (its `os`
  `windows`, CPUs, memory, display at 192 ppi, Windows' 200 %, and MAC; a clone keeps its image's
  MAC, as each twin's user network is its own and a saved state loads only into the machine it was
  saved from), `disk.qcow2`, `vars.fd` (the firmware's variables) and
  `agent.token`; a twin holds the same beside `twin.json`, whose `engine` is `qemu`. The machine:
  `qemu-system-aarch64 -nodefaults -machine virt,highmem=on,gic-version=3 -accel hvf -cpu host`,
  the Arm firmware QEMU ships (`../share/qemu/edk2-aarch64-code.fd` from the `qemu-system-aarch64`
  found on `PATH`) read-only and the twin's `vars.fd`, the disk on `virtio-blk-pci`
  (`discard=unmap,detect-zeroes=unmap`; never NVMe, which cannot be saved), `virtio-net-pci` on user
  networking, `qemu-xhci` with `usb-kbd` and `usb-tablet`, `virtio-gpu-pci` at the display's size
  (`ramfb` only while Setup runs, T59), `-rtc base=localtime`, QMP on the twin's `monitor.sock`, the
  screen and the agent as T63 and T64 say. A path is passed with every comma doubled, as QEMU reads
  it. `create` clones every file copy-on-write, never through a qcow2 backing file, so the saved
  state travels with the disk; `--cpus`, `--memory` and `--display` change the clone as T12 says,
  and a clone whose machine differs from its image's boots cold, as a saved state loads only into
  the machine it was saved from. `up` starts a clone never started before from `ready`
  (`-loadvm ready`, then the guest's clock set from the host through the agent), a twin suspended
  from `suspend`, any other cold; `--fresh` always boots cold. `down` asks the agent to shut down,
  QMP `system_powerdown` without one, and kills QEMU after 90 s; `--suspend` saves the state
  `suspend` in the disk (QMP `stop`, then `savevm suspend`) and ends QEMU; `--force` kills it. `rm`
  stops and deletes. A runner process (`twin`) owns QEMU, its QMP and the ready listener, as the
  `vz` runner does; QEMU is never left to run on its own (no `-daemonize`). `list`, `show` (T6, T7,
  T40) carry the same `machine` facts, `saved` when a state waits.
- **T63 The screen** of a `qemu` twin is QEMU's VNC on `127.0.0.1` at a port from 5900 up picked at
  `up`, with a password: a new random one of 8 letters and digits at every `up`, set through QMP
  `change-vnc-password` before `up` answers and before any client could connect, and written into
  the record's `screen` URL (`twin.json` mode 0600). The keymap is X11's (T13's names are read as
  they are: `ctrl+c` is Control, `cmd` is the Windows key). Characters a US layout cannot type go
  through the agent's clipboard (T11).
- **T64 The agent on Windows** is this `twin` built for `windows-aarch64` (`twin-windows-arm64.exe`
  beside `twin`, the checkout's `scripts/guest-windows` build, or `$TWIN_GUEST_WINDOWS`; with none,
  `image install` is `engine`, naming those), the same protocol (§4) over TCP: it listens on
  `tcp://0.0.0.0:7000` in the guest, and QEMU forwards a port of `127.0.0.1` picked at `up` to it.
  The host's first line on every connection is `{"token":"<hex>"}`, the image's agent token (32
  random bytes made at `image install`, kept 0600 in the image and its clones); a connection with
  another token, or none, is closed unanswered. It announces itself by connecting once to
  `10.0.2.100:7001` and writing the line `ready`, which QEMU hands to the runner (`guestfwd` to a
  socket of the runner), as vsock 7001 does for `vz`; the runner answers with the image's hello,
  and the agent, which carries no token of its own, keeps the first it is told in
  `C:\Program Files\localix-twin\agent.token` (T24). The task that starts it at sign-in runs
  `twin.exe guest serve --listen tcp://0.0.0.0:7000 --token-file "C:\Program
  Files\localix-twin\agent.token" --announce tcp://10.0.2.100:7001`, with no console window; its
  programs run without one too, a timed-out one's whole tree killed. Built for Windows, `twin` is
  this agent alone: every other command is `unsupported`. Its `ready` (T57) reads the input desktop
  (`Default`, not the sign-in or a secure desktop: the session), the taskbar (`Shell_TrayWnd`
  shown: the desktop), the open system dialogs (visible `#32770` windows, by title and the program
  that owns them) and the system's DPI (96 is 100 %), and waits on the desktop's window events for
  the first three; the scale is said, never waited on. After `-loadvm ready` the runner sets the
  guest's clock with `Set-Date` through the agent. `sh` runs `powershell -NoLogo -NoProfile
  -Command`; `--sudo` changes nothing (the agent already runs elevated); `put` and `get` take a
  file as §4 says and a directory through `tar.exe` under PowerShell; its `display` op sets the
  resolution and the scale; `permissions`, `record` and `guest display` are `unsupported` until
  they are built.
