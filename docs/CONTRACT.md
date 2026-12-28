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
  Mac), `emulator` (an Android device of the Android SDK's emulator on this Mac; §12), `simulator`
  (an iPhone of Xcode's iOS Simulator on this Mac; §13) or `attach` (a machine somebody else runs,
  any OS, reached by its screen over VNC and, on macOS or Linux, its agent; §11). More engines come
  later (`T1`); nothing outside the engine's own module names a concrete engine.
- **Guest OS**: `macos`, `linux`, `android` or `ios`, the OS the twin runs (twin's agent runs on
  all but `ios`). Behaviour that depends on it
  (styling commands, paths, the machine the `vz` engine builds, how an image is installed and
  prepared) is chosen by the OS strategy, never by `if` chains spread through the code. An
  image's bundle says its OS (its platform: a Mac's hardware model and identifier, or a Linux
  machine), and a twin made from it takes that OS.
- **Screen**: the twin's display, reached over RFB (VNC). **Agent**: `twin guest`, running inside
  the twin, which runs commands and moves files for the host.

## 2. Home and records

- **T2** The home is `$TWIN_HOME`, else `~/.localix-twin`. `twin` creates it on first use,
  for its user alone (mode 0700), and closes a default home that is open to others; a `$TWIN_HOME`
  that was there keeps its mode. A record that holds a screen's password (`twin.json`, and
  `run.json` of a running twin) is read by its owner alone (0600) in any home; one an older `twin`
  left open is closed when a command next reads it.
- **T3** Each twin is the directory `$TWIN_HOME/twins/<name>/` holding `twin.json`:

  ```json
  { "version": 1, "name": "demo", "engine": "attach", "os": "macos",
    "screen": "vnc://:secret@127.0.0.1:5900", "agent": "tcp://127.0.0.1:7000" }
  ```

  A `vz` twin also holds its machine's bundle in `vm/`: `vm.json` (what the machine is),
  `disk.img` and `aux.img` (a Mac's NVRAM, or a Linux machine's EFI variables). A Tart VM directory
  (`config.json`, `disk.img`, `nvram.bin`) is read as a source and copied into that layout (`T12`).
  Fields a version does not know are an error, never ignored.
- **T4** Two `twin` processes never corrupt a record: writes go to a temporary file and are renamed
  into place. `twin rm` removes a twin whose record is missing or cannot be read, or whose bundle is
  gone, as an interrupted `create` or `rm` leaves it; while a runner holds the machine of an
  unreadable record, `rm` is `engine`. One runner at a time holds the machine of a `vz`, Android or
  iOS twin, by a lock on `vm/run.lock` that ends with its process, so what a dead runner left never
  reads as running. While a twin starts, another `up` waits for that start instead of making a
  second one, `down` waits for it and then stops the twin, and `down --force` and `rm` end it: that
  `up` is `engine`, and they answer once it has let go of the disk it was preparing.
  `down` answers once the twin is let go, so the next command finds it stopped.

- What `twin setup` (T69) brings for Android is in the home and nowhere else: `android/sdk` (Google's
  packages), `android/avd` (the phone twins are made from), `android/accepted` (which terms were
  accepted), and the downloads in `cache/android` while they last. `vm/run.version` of a running
  `vz`, Android or iOS twin is `<pid> <version>` of the `twin` that runs it (T70). Google's emulator and
  adb keep their own settings and adb's key in `~/.android`, as they do for everyone; the key is made
  before the first device starts, as a device trusts no later one.

## 3. The command line

Every command takes `--json`: then stdout holds exactly one JSON value and nothing else (`setup`,
T69, says one a line, each its whole state so far), and a failure is
`{"error":{"code":"<code>","message":"..."}}` on stdout with a non-zero exit. Without `--json` the
output is for people. Exit codes: 0 success, 1 the operation failed, 2 usage error (unknown command
or flag, bad value), 3 the twin does not exist, 4 a timeout.

Error codes: `usage`, `not_found`, `exists`, `invalid_name`, `unreachable` (an endpoint does not
answer), `auth` (the screen refused the password), `timeout`, `engine` (the engine failed), `guest`
(the agent answered with a failure), `unsupported` (this engine or OS cannot do it), `consent`
(somebody else's terms, or an administrator's word, are the person's to give and were not given;
T69).

| Id | Command | Does |
| --- | --- | --- |
| T5 | `twin attach <name> --screen <vnc-url> [--agent <url>] [--os macos\|linux]` | Records a twin of the `attach` engine: any machine whose screen speaks VNC, whoever runs it and whatever OS it runs (§11). `os` is the OS of its agent and defaults to `macos`. An existing name is `exists`. |
| T6 | `twin list` | Every twin: `[{name, engine, os, screen, agent, state, machine?}]`, sorted by name (T40). `state` is `running`, `stopped` or `unknown`. Without `--json`, a table with a header: name, state, engine, OS, image, CPUs, memory, disk size, IP address, uptime; `-` where a fact is unknown. A twin whose record cannot be read hides no other: it is `{name, state: "unknown", error}`, in the table a row `unknown` with that reason after it; `twin rm` removes it. |
| T7 | `twin show <name>` | The record, its state and its machine (T40). Without `--json`, a card of one fact a line. |
| T67 | `twin open <name>` | Opens the twin's screen in a window of this Mac for a person to work in: the system's Screen Sharing, given the screen's address. A twin that is not running is started first (`starting <name>` on stderr), with no wait for its agent; one that `twin` does not start fails as `up` does. Answers `{opened, started}` and returns once the window was asked for. A screen twin serves itself (an iPhone's, an Android's) speaks RFB 3.3, 3.7 and 3.8 and sends pictures in the true-colour format its client asks for, of 8, 16 or 32 bits a pixel. The address, which carries the password, is never an argument of a program. Elsewhere than on macOS, `unsupported`. Other commands go on working beside the window. |
| T68 | `twin view <name>` | The twin's screen as a live H.264 stream on standard output, and its input on standard input, for a program that shows the twin (§7a). Starts nothing: a twin that does not run is `engine`, one somebody else runs (`attach`) `unsupported`. Standard output carries the stream's messages alone, so a failure is said on standard error, `--json` or not, with the usual exit code. It ends, exit 0, with the twin, with its standard input, or when it is killed. |
| T8 | `twin rm <name>` | Removes the record (and for `vz`, stops the VM and deletes its clone). |
| T9 | `twin screenshot <name> [-o file] [--scale f] [--max n] [--region x,y,w,h] [--space shot\|screen]` | One frame as PNG. With `--json`: `{path, width, height, screenWidth, screenHeight, scale, region {x,y,w,h}, ms}`, `region` in screen pixels; without `-o` the PNG goes to a file in the twin's directory and its path is printed. `--max n` scales so the longer side is at most `n` (default 1568); `--scale` wins over `--max`. `--region` is read in the same space as a click (T10): by default the last full screenshot's pixels, with `--space screen` screen pixels; it is cut before scaling. A shot with `--region` is a picture to look at and never becomes the click space; only a full shot does. |
| T10 | `twin click <name> <x> <y> [--button left\|right\|middle] [--double] [--space screen\|shot]` | Moves the pointer and clicks. `--space shot` (default) reads `x y` in the last full screenshot's pixels (T9) and maps them through its scale to screen pixels; with no screenshot yet they are screen pixels. `screen` takes screen pixels. A last screenshot of a screen of another size (its resolution changed since) is not used: `usage`, asking for a new screenshot. The answer is `{x, y, space}`: the screen pixel pressed and the space the coordinates were read in (`shot`, or `screen`, also when no shot was there). `scroll` and `drag` read their points the same way. |
| T11 | `twin type <name> <text>` | Types the text, Unicode included (an iPhone twin refuses what it cannot type, §13): characters that need Shift on a US layout are sent with Shift held; `\n` is Return, `\t` is Tab. The command returns once the screen had time to take every key, so a click sent next never overtakes the text: a `vz` twin's screen gets a key event every 2 ms and an Android twin's every 10 ms, as both lose keys sent at once; other screens get them in one piece. On those two `type`, with or without `--cps`, waits before its first key and after its last until 250 ms have passed with neither input nor a change of the screen, 2 s at most each time: an app that lags reads a click before keys the guest already has, and a key before the click that chose its field. The time before the first key is not in T47's `ms`. `key` (T13) is spaced the same way and does not wait for the screen. |
| T13 | `twin key <name> <combo>` | A key or chord: `return`, `escape`, `tab`, `space`, `delete`, `up`, `f5`, `cmd+t`, `cmd+shift+4`, `ctrl+c`, `alt+left`. Modifiers: `cmd`, `ctrl`, `alt` (`option`), `shift`; a modifier alone is a key too (`cmd` on a Windows screen is the Windows key). Unknown names are `usage`. |
| T14 | `twin scroll <name> <x> <y> <dy> [--dx n]` | Scrolls `dy` notches (negative is up) at the point. |
| T15 | `twin drag <name> <x1> <y1> <x2> <y2>` | Presses at the first point, moves, releases at the second. |
| T16 | `twin wait <name> [--idle ms] [--timeout ms]` | Returns once the screen has not changed for `--idle` (default 500) ms; `timeout` (exit 4) if it keeps changing past `--timeout` (default 10000). Driven by the screen's updates, not by polling the picture. |
| T17 | `twin exec <name> [--timeout ms] [--cwd dir] -- <argv…>` | Runs a program in the twin through its agent. `--json`: `{exit, stdout, stderr, ms}`. Without `--json` the program's stdout and stderr are passed through and `twin` exits with its code. A program it leaves in the background does not hold the answer (T25). |
| T18 | `twin put <name> <local> <remote>`, `twin get <name> <remote> <local>` | Copies a file in or out through the agent, bytes exact. A directory is copied whole, recursively, to the path named (made when missing): modes, symbolic links and the files an app's code signature covers stay as they are, extended attributes (quarantine among them) are left behind. It travels as a tar stream through `sh` (T38), so the twin needs `tar`. The answer names the path and, for a directory, `"dir": true`. |
| T38 | `twin sh <name> [--cwd dir] [--env K=V,…] [--sudo] [--timeout ms] [--json] -- <command…>` | Runs the words after `--`, joined by spaces, as one command line in the guest's login shell (`zsh -l -c` on macOS, `bash -l -c` on Linux, plain `sh -c` on Android), in `--cwd` or the agent's home. Without `--json` its output passes through as it comes and `twin` exits with its code; standard input that is not a terminal reaches it byte for byte. `--sudo` runs it as root through `sudo -n`. With `--json`: `{exit, stdout, stderr, ms}`. Past `--timeout` it is killed and the answer is `timeout` (exit 4). A program it leaves in the background goes on and does not hold the answer (T25). A host that hangs up (Ctrl+C) kills it and what it started. On the wire (§4): an `sh` request takes its connection; the host sends `{"in":<base64>}` and `{"eof":true}`, the agent `{"id","out"}`, `{"id","err"}` as output comes and `{"id","exit","ms"}` last. |
| T19 | `twin style plan <profile.json> [--os macos\|linux]` | Prints the steps a style profile becomes for that OS, as JSON, changing nothing (§5). |
| T20 | `twin style apply <name> <profile.json>` | Runs those steps in the twin through its agent, in order, stopping at the first failure and naming it. |
| T21 | `twin guest serve --listen <url>` | The agent itself (§4). Runs until killed. |
| T44 | `twin guest display [--set WxH] [--dry-run]` | Run inside a macOS guest (through `exec` or `sh`): the main display's mode and every mode it offers, `{current, modes:[…]}`, each mode `{width, height, pixelWidth, pixelHeight, scale}` in points and pixels, `scale` the backing scale factor (2 on a Retina mode). `--set` picks the mode of those points as T42 says and makes it the display's, answering `{set}`; with `--dry-run` it answers the pick and changes nothing. A size with no mode is `usage`, naming the sizes there are; without a display, `unsupported`. |
| T46 | `twin move <name> <x> <y> [--glide ms] [--space shot\|screen]` | Moves the pointer without pressing. With `--glide`, the pointer travels from where `twin` last put it on this twin (the screen's centre the first time) along a straight line, eased in and out, one step every 1/60 s, arriving after `ms`; without it, at once. `twin click` and `twin drag` take `--glide ms` too: the click glides to its point first; the drag glides to its start with no button, then carries the button to its end over the same `ms`. Answers `{x, y, ms}`, the screen pixel reached and the time it took. The last point is kept per twin, so the next glide starts there. |
| T47 | `twin type <name> <text> [--cps n]` | With `--cps`, the characters go at about `n` a second (1 to 100): each gap is the mean `1/n` s varied by up to a quarter, the same text always the same rhythm, a little longer after a space or punctuation, as a person types. Without it, at once (T11). Answers `{typed, ms}`. |
| T48 | `twin do <name> <steps.json\|->` | Runs a list of steps in one screen session, in order, stopping at the first failure: `{"move":[x,y],"glide"?}`, `{"click":[x,y],"button"?,"double"?,"glide"?}`, `{"drag":[x1,y1,x2,y2],"glide"?}`, `{"scroll":[x,y,dy],"dx"?}`, `{"type":"text","cps"?}`, `{"key":"combo"}`, `{"wait":{"idle"?,"timeout"?}}`, `{"pause":ms}`, `{"screenshot":{"max"?,"o"?}}`; each step may carry `"space"`. A step with no known key, with two, or with an option its action does not take, inside `wait` and `screenshot` too, is `usage` before anything runs. Answers `{steps:[{step, ms, …}], ms}`, each step what its command answers; on failure, the error names the step's index and the steps done before it. |
| T49 | `twin record start <name> --to <dir> [--fps n] [--cursor\|--no-cursor] [--clicks] [--codec h264\|hevc] [--camera] [--zoom z] [--aspect a]`, `twin record stop <name>`, `twin record status <name>` | Records the twin's screen as video into a new file in `dir` on this Mac (made when missing), named `<name>-<UTC time>.mp4`, at most `--fps` frames a second (default 60, 1 to 120), encoded `h264` unless told, as fragmented MP4, so the file grows as the recording goes and a recording cut off is still playable. A macOS twin with an agent records inside: the agent captures the main display at its pixel size, the cursor drawn unless `--no-cursor`, a ring where a button goes down with `--clicks`, and streams the file out. Any other twin (Linux, Android, iPhone, an attached screen, a macOS twin with no agent) is recorded on this Mac from its screen: each picture the screen draws, at the screen's size, a picture that comes sooner than `--fps` allows taken at the next slot so the video ends on what the screen last showed; `--cursor`, `--no-cursor` and `--clicks` change nothing there, as the screen's pictures carry no pointer. While it records, every pointer event, press and typing `twin` sends to that twin, from any process, is kept on the twin's tape (`record.tape.jsonl` in its folder, there only while a recording runs); when it ends, the tape becomes `<name>-<UTC time>.acts.json` beside the video, the acts timed from the video's first frame, the moment the agent says it was written. `--camera` (or `--zoom`, `--aspect`) also films the video through the live camera (T51) when it ends. `start` returns once the first fragment is written: `{path, pid}`. `stop` ends it and answers once the file is whole: `{path, bytes, ms, frames, acts}`, with `film: {path, bytes, frames, width, height}` when the film was made, or `filmError` when it was asked for and could not be. `status` answers `{recording:false}` or `{recording:true, path, bytes, ms}`. While the screen is still, its last picture is written again twice a second, so the file keeps growing and `start` returns within about two seconds; the video's time starts at its first frame. One recording per twin: a second `start` is `exists`; `stop` with none running is `not_found`; a recording that ended by itself (the disk is full, the screen is gone) fails with its reason at the next `stop`, once, and never as a success with a cut file; one whose recorder was killed, or had no room for its outcome, fails there too, naming its file. `twin down` and `twin rm` (`twin_down`, `twin_rm`) of a twin that is recording end the recording first, as `stop` does, and add it to their answer as `recording`, or `recordingError` with why it did not end well, which stops neither: a recording that is not whole in 60 s (5 s for `down --force`), as when the guest hangs or a long film is being made, is left to its recorder to end. A `down` that is refused leaves it running; a `down` or `rm` that fails after it ended says so in its error. A `start` that fails leaves no empty file in `dir`. A macOS guest's agent must be the image's (signed `ai.localix.twin`, as `image prepare` installs it), since Screen Recording is allowed to that identity; its error passes through as `guest`. A screen that sends no whole picture within 15 s fails `start` as `timeout`. |
| T53 | `twin up <name> --wait`, `twin record start` | The guest's agent is kept as new as this `twin`: its `ping` answers `protocol` (2 since recording, 3 since a program left in the background holds no answer; an agent that does not say is 1). On `up --wait`, once the guest announced itself, and before a recording starts, a `vz` macOS twin whose agent's protocol is lower has it replaced: this `twin`, signed as `ai.localix.twin` (the identity its permissions are granted to, so they stay), is put at `/usr/local/bin/twin` and started again, and the new agent's announcement is awaited as at boot. An agent up to 0.2.3 handed its listening socket to the programs it started: while one of them still runs, or when that cannot be told, the older agent stays as it is and keeps answering, which `twin` says on stderr, and it is replaced at the first `up --wait` after a `down`. An image keeps its own agent, so each new twin of an older one is brought up to date at its first `up --wait`, unless `image warm` saved the image's machine anew (T65); a Linux twin keeps the agent its image was made with (T54); the service that posts "App Background Activity" is turned off for the next sessions and its alert closed. A runner started by an older `twin` cannot be told to await it: `engine`, saying to stop the twin and start it again. Before a recording starts, the notification alerts on a `vz` macOS guest's screen are closed. A `vz` macOS twin started cold (not resumed) whose disk does not yet approve the agent's screen captures without the picker gets that approval written once (as `image prepare` writes it, T43), so its first recording never asks. |
| T51 | `twin record camera <video> [--preset short\|demo\|square\|screen] [--zoom z] [--aspect source\|16:9\|9:16\|1:1] [--from ms] [--to ms] [--out file] [--keep-pauses] [--codec h264\|hevc]` | Films a recording `twin` made again through a live camera, into `--out`, by default `<video name>-camera.mp4` beside it, replacing an earlier one; the recording itself never changes. The camera is decided from the acts file beside the video and, for typing, from the video's own frames, nothing else, so the same recording always gives the same film: it comes in to `--zoom` (default 1.8, 1 to 4) so that it is in by a press or typing; presses close in time (2.5 s) that one crop holds together with room around them are one shot, filmed from their middle without moving between them; stays in until 1.6 s after the last, follows the pointer once it leaves the middle half of the frame, and goes back out when things are quiet; while text is typed it frames the line the text went into (from frames just before the typing, a moment into it and just after it: the topmost band that kept changing, and in it the leftmost run that did, so a title changed by the first key, results below the line and an icon off at its end are left out; the pointer's own surroundings too), keeping the line in view as it grows; a key or a paste, typing shorter than 100 ms, is not typed text: the camera shows what it changed (from a frame before it and one 0.9 s after), coming only as close as shows all of it, and, when that is wider or taller than any crop, the part where the next press within 3 s will be; where nothing is found the camera stays with the pointer. Unless `--keep-pauses`, dead time is cut: a stretch of at least 1.2 s with no act within 0.5 s before or 0.7 s after it and the screen still (frames every 250 ms that differ in at most 0.04% of their pixels below the menu bar) is cut down to 0.45 s, to 0.7 s at the start and 1.2 s at the end; the parts kept are played one after another, and the camera is decided on the film's own time, so it moves on smoothly across a cut. Every move is eased by a critically damped spring, every crop stays inside the frame, the picture is scaled with a Lanczos filter and sharpened a little as much as it is enlarged. `--preset` names a lens: `short` (9:16, zoom 2.2), `demo` (16:9, 1.8), `square` (1:1, 2.0), `screen` (source, 1.8); `--zoom` and `--aspect` override it. `--aspect` (default `source`) is the film's shape: `source` keeps the screen's at most 1920 wide, `16:9` is 1920×1080, `9:16` 1080×1920, `1:1` 1080×1080. `--from` and `--to` (ms from the video's start) film only that part; `--to` before `--from` is `usage`. Answers `{path, bytes, frames, width, height}`. A video with no acts file beside it is `not_found`; an unknown preset is `usage`; elsewhere than macOS it is `unsupported`. |
| T52 | `twin record sheet <video> [--count n] [--width px] [--out file]` | A contact sheet of any video: `--count` frames (default 12, 1 to 48) spread evenly over it, each `--width` pixels wide (default 320, 120 to 960), four to a row on a near-black ground, written as one PNG to `--out`, by default `<video name>-sheet.png` beside it. Answers `{path, width, height, at}`, `at` the time of each frame in ms, left to right, top to bottom. A video that is not there is `not_found`; a count or width outside its range is `usage`; elsewhere than macOS it is `unsupported`. |
| T66 | `twin prune [--yes]` | What installs cut on the way left on the disk, `{leftovers: [{path, bytes}], inUse: [path], removed}`, removed only with `--yes`: in the cache, cut downloads (`*.part`), restore images this `twin` fetched whole for one install that did not end, and Android packages (T69) not yet put in place, zipped or half unpacked; in `images/`, the folders an image grew in and a half put warm start. Never a twin, an image or a restore image kept with `--keep-ipsw`. What may be in use now is left alone and named in `inUse`: what a running install holds by its lock and, as a `twin` up to 0.2.3 takes none, what was written within the last 60 s, what a program has open, and what a running command line names (a restore image also while any `twin image install` runs). `bytes` counts the blocks allocated, those a clone shares included, so it is at most what comes free. |
| T22 | `twin mcp` | The MCP server on stdin and stdout (§6). |
| T23 | `twin version` | `{name:"localix-twin", version}`. |
| T43 | `twin image prepare <name> --from <image> [--memory MiB] [--display WxH[@ppi]] [--timeout ms]` | Makes image `name`, the one image every twin starts from, out of a bare install (`image install --bare`: macOS installed, never started), with no hand on the screen: the user `twin` (password `twin`, an administrator, `sudo` without a password), logging in by itself, Setup Assistant done, the agent (this `twin`, signed as `ai.localix.twin`) starting at login, Accessibility, Screen Recording and Automation of System Events and Finder allowed for the agent (T41), then three steps in order, each in one place in `images/macos/` and carried in `twin`: the developer tools (`dev.sh`), the golden settings (`golden.sh`: dark, the lab's wallpaper, no sleep, no automatic updates, no background-item banners, Remote Login by key alone: `sshd` takes no password), and the services nobody at the screen uses turned off (`lean.sh`, kept in the guest so a style profile can turn one back on, T45). The agent's screen captures are approved without the picker (macOS 15 and later ask "bypass the system private window picker" at a program's first capture and every 30 days; the approval, keyed by the agent's path, is written with every date in 2100). What the tools' install left for a person (the "Software Update Available" item its catalogue scan posted, and the badge it puts on System Settings) is cleared while the machine is stopped, and the user's follow-up store is locked, as macOS scans for updates again about two minutes after every boot whatever its settings say: no twin of the image shows that badge. Last, the machine is started once more and stopped only after its desktop is drawn (the Dock with its icons on the screen), so a clone's first boot shows its desktop as soon as it is ready. The image has 4096 MiB unless `--memory`, and a 3024x1964 display at 254 ppi unless `--display`. The source never changes: a clone is prepared, and `name` exists only once it was ready and stopped clean. Progress goes to stderr, a line a step; `--json` answers `{image, ms}`. A source that was ever started is `usage`; past `--timeout` (default 2700000) it is `timeout` and nothing is left. |
| T41 | `twin permissions <name>` | What the guest's agent may do on its own screen, read and changed by nothing (no prompt): `{accessibility, screenCapture, automation {"com.apple.systemevents", "com.apple.finder"}}`, the first two `true` or `false`, each automation target `allowed`, `denied`, `ask` (never answered: the first use will prompt) or `notRunning` (it cannot be told until the target runs), or `error <status>` for another answer of the OS. A `vz` macOS twin's answer also carries `captureWithoutPicker`, which the host adds: `true` once its disk approves the agent's screen captures without the picker (written as T43 and T53 say, at a cold start by this `twin`), `false` before, when a program's first capture in the guest (the agent's recording, `screencapture` through `sh`) brings up macOS's "bypass the system private window picker" question, which synthetic input cannot answer; stopping the twin and starting it again (`down`, then `up`) approves it. No link on the guest's disk is followed when the approval is written: a disk with one on that path starts without the approval, the twin's log says why, and the answer stays `false`. Elsewhere than macOS, `unsupported`. Programs the agent runs (`exec`, `sh`, `style apply`) act with these permissions. Without `--json`, one line each. An agent that does not know the request is `unsupported`. An image keeps what its guest allowed: `image prepare` (T43) allows all of them for any `twin` signed as `ai.localix.twin`, so a new agent build keeps them; `images/macos/permissions.sh` asks for each on the screen in an image made otherwise. |
| T40 | (`list`, `show`) | A twin whose engine runs it on this Mac (`vz`) carries `machine`, each fact present only when known: `image` (what it was made from), `createdAt`, `cpus`, `memoryMib`, `display {width, height, ppi}`, `disk {sizeBytes, allocatedBytes}` (allocated counts the blocks a clone still shares with its image), `mac`, `saved` (a suspended state waits), and while it runs `pid`, `startedAt`, `uptimeS`, `ip` (from the host's DHCP leases), `suspendable` and `ready` (its guest's agent has announced itself; the state reads `running, ready` or `running, booting` in text). Times are seconds since the Unix epoch. Reading them disturbs nothing: no screen session, no wait. An `attach` twin has no `machine`. |
| T69 | `twin setup <linux\|android\|ios> [--check] [--accept-licenses]` | What twins of that OS need on this Mac, brought step by step, and only what is missing, so it is also what mends it. With `--json` standard output carries one JSON object a line, each the whole state, `{setup: {os, ready, download, licenses: [{name, url}], steps: [{id, name, state, received, size, said, act?}]}}`: `state` is `waiting`, `running`, `done`, `person` or `failed`; `received` and `size` are bytes, null for a step without any; `said` is what the step does now, or why it failed, in words for a person; `download` the bytes still to come, 0 when none and null when not known; `licenses` the terms that come with what is missing, none once `ready`. A state is written when something in it changes, at most four a second while bytes come. Without `--json`, a line for each step that changed. `--check` writes one state, changes nothing, asks no network and answers in under half a second (what a program of this Mac does not say within 400 ms counts as missing). A step whose `state` is `person` waits for the person, and `act` is what to press: `{label, url}` to open, or `{label, run: "admin"}`, the system's own administrator dialog, which `twin` has put up; twin never asks for a password. What they do is noticed by itself, by the system's events. A setup that fails ends with the step `failed` and the usual error line. Ctrl-C, a kill or a closed standard output ends it with everything done kept: a cut download goes on from where it was, and one whose connection breaks after bytes came is resumed up to four times. Everything downloaded is pinned to one version and its SHA-256. What this disk has no room for, a phone's own disk with it, fails before its first byte comes, saying how much is needed. Once `ready`, `twin create <name> --os <os>` needs nothing more. **linux**: `system` (Ubuntu's cloud image) and `prepare` (the image `ubuntu`, T54). **android**: `tools`, `system`, `phone` (§12); without `--accept-licenses`, unless these very terms were accepted before, `consent`, naming their addresses, and nothing is written. **ios**: `xcode`, `terms`, `system` (§13). `macos` is `unsupported`: `twin image install` makes its image. |
| T70 | `twin doctor [--fix <id> [--accept-licenses]]` | What an update of `twin`, a deleted file or a crash left wrong, read from this Mac's files: `{problems: [{id, twin, os, said, fix}]}`, `twin` and `os` null where there is none, `fix` `restart`, `setup`, `update` or null when `twin` has no way to mend it. `older:<twin>`: it is run by an older `twin` than this one (`restart`: down, then up without its shares). `unready:<os>`: twins of that OS exist and what they need is not all here (`setup`, T69). `broken:<twin>`: its record is a newer `twin`'s (`update`), or cannot be read, or its machine, or the Android system it was made from, is gone (null). With `--fix` that one problem is mended, what is done said on standard error, and the answer is what is left; a problem that is no more is no error, one with `update` or null is `unsupported`, an id of no such form is `usage`. |
| T54 | `twin image install <name> --os linux [--bare] [--disk GiB] [--cpus n] [--memory MiB] [--display WxH[@ppi]] [--timeout ms]` | A Linux image on the `vz` engine, made unattended in about a minute: Ubuntu's minimal cloud image (24.04 LTS, arm64), pinned to a dated release and checked against its published SHA-256, downloaded into the cache and resumed when cut; its qcow2 is written as a sparse raw disk grown to `--disk` (default 32 GiB). The machine boots through EFI (its variable store made at the first start), with a virtio screen, a USB keyboard and pointer, and the agent on vsock. The first boot reads a NoCloud seed (`images/linux/user-data`, `seed.sh`): the user `twin` (password `twin`, `sudo` without a password), the agent (the `linux-arm64` build of this `twin`) started by systemd, DHCP on any wired card so every clone has its own address, cloud-init off afterwards. Then, without `--bare`, the steps of `images/linux/`, each in one place and carried in `twin`: the desktop (`desktop.sh`: Xfce on X11, LightDM logging `twin` in by itself), the golden settings (`golden.sh`: dark, the lab's wallpaper, no desktop icons, never blank or asleep, no key repeat, no notifications or saved session, no automatic updates, no boot menu or network wait), and `finish.sh` (a new machine identifier at each clone's first boot); last the machine starts once more and stops only once the desktop is drawn. CPUs and memory default to 4 and 4096 MiB, the display to 1280x800 at 96 ppi. Without `--bare` the bare image `<name>-bare` is prepared into `name` and removed (one a person made is used and stays), and stays when preparing fails, for the next `image install <name> --os linux` to go on from, with that command's options as T12 says (`twin image prepare <name> --from <name>-bare`, which picks the Linux steps by the source's OS); with `--bare`, `name` is the bare image, the seed done and the agent running. Progress goes to stderr; `--json` answers `{image, os, bare, ms}`. With no agent for `linux-arm64` (`twin-linux-arm64` beside this `twin`, as a release carries it, the checkout's `scripts/guest-linux` build, or `$TWIN_GUEST_LINUX`) it is `engine`, naming those. |
| T65 | `twin image warm <name> [--timeout ms]`, `twin create`, `twin up` | A macOS image's warm start: its machine booted once, its desktop drawn and its services settled (20 s), then saved as it runs beside the image's cold disk, which does not change. `image install` and `image prepare` do it last (a failure there is said and leaves a whole image); `image warm` does it for an image that `image make` saved or that was made before, or again. The first `up` of a twin made from a warm image at the image's own size resumes that machine, in about 4 s, instead of booting. A resumed machine wakes with the time it was saved at: `up --wait` sets a macOS guest's clock from this Mac's when it is 2 s off or more, before it answers. The framework restores a machine only under the network address it was saved with, so one twin at a time runs with an image's warm address: a twin first started meanwhile boots, with its own, and one that started warm has its own again from its next boot. `up` boots too with `--fresh` or `--share`, and when the state cannot be restored. While the Mac's screen is locked no state can be: `up` of a suspended twin is then `engine`, saying to unlock or to pass `--fresh`, and the state stays; a new twin boots instead of starting warm. A suspended twin whose address another running twin has is `engine` and keeps its state; so is `up --share` of any suspended twin, whose disk would move on under its saved memory. `image warm` of a Linux image is `unsupported`. |
| T55 | `twin create <name> --os macos\|linux\|android\|ios [--from …]`, MCP `twin_create {name, os?, from?}` | The OS an agent asks for; `android` is §12's and `ios` §13's. Without `--from`, the twin is made from the newest image of that OS (`image list` shows each image's OS); with neither, `usage`; with no Linux image yet, `ubuntu` is made first (T54), progress on stderr (`twin setup linux`, T69, makes the same one ahead of time and says its steps), and a second `create` meanwhile waits for it and uses it; with no macOS image, `not_found` naming `twin image install`. With both, an image or a twin of another OS than `--os` is `usage` and nothing is left, unless `--os android` means a device of this Mac by that name. The answer is `{created, os, from}`; the record's `os` is the image's, read from its bundle, never assumed. |
| T39 | `twin`, `twin help`, `twin --help`, `twin -h`, and `--help` or `-h` after any command | Prints the commands with their flags, the docs' address, the source and how to support the project (`https://buymeacoffee.com/localix`), exit 0. After `--` the two flags are the guest program's. An unknown command or flag is `usage` and names `twin help`; an unknown command's answer lists every command. |
| T12 | `twin image install <name> [--bare] [--ipsw <file>] [--disk GiB] [--cpus n] [--memory MiB] [--display WxH[@ppi]] [--keep-ipsw]`, `twin image make <name> --from <image\|twin\|tart-vm-dir> [--cpus n] [--memory MiB] [--display WxH[@ppi]]`, `twin image list`, `twin image rm <name>`, `twin create <name> --from <image\|twin\|tart-vm-dir> [--cpus n] [--memory MiB] [--display WxH[@ppi]]`, `twin up <name> [--fresh] [--share name=path[:ro],…] [--wait [--timeout ms]]`, `twin down <name> [--suspend\|--force]` | `vz` engine. `image install` makes an image from Apple's restore image: the newest one for this Mac unless `--ipsw` names a file, downloaded into the cache and resumed when cut, and removed once the image is made unless `--keep-ipsw` (a file named with `--ipsw` always stays, and so does one an earlier `--keep-ipsw` kept); an install that fails says the path and size of the download that stays for the next try, one that cannot be read as a restore image is removed (a kept one is named instead), and before a download those that cut installs left of other macOS builds are removed; CPUs and memory default to 4 and 4096 MiB and are raised to what the image needs; the disk (default 64 GiB) is sparse; progress goes to stderr, and the image exists only once the install finished. Without `--bare` the install is made ready by `image prepare` (T43) into `name`, and the bare install, made as `<name>-bare` on the way, is removed once `name` exists; if preparing fails, the bare install stays as `<name>-bare` so preparing again (`twin image prepare <name> --from <name>-bare`) needs no second download, and `image install <name>` again goes on from it; a `<name>-bare` a person made is gone on from too, and stays. Going on, `--cpus`, `--memory` and `--display` set the ready image's; a `--disk` or an `--ipsw` that is not the bare image's own is `exists`, naming the option and `twin image rm <name>-bare`. With `--bare`, `name` is the bare install itself. One command at a time makes an image of a name (`image install`, `prepare`, `warm` and `make`, and the first `create --os linux`): another waits, saying so on stderr. What a command that was cut left (the twin `<name>-prepare` or `<name>-warm` it worked in, its machine still running or its disk still attached, a half-made image, a `<name>-bare` whose `name` is ready) is removed when an image is made next, and only that: a twin or an image a person made under such a name carries no mark of ours and stays, a `<name>-bare` a person named as the `--from` of `image prepare` or `image make` is theirs from then on and stays too, and a command that needs the name of such a twin is `exists`, naming it. An image still being made is in no list and starts no twin. `create` clones (copy-on-write) with the same machine identifier and a new MAC; a running or a suspended twin is refused as a source of `create` and `image make` (`engine`), a suspended one because what its guest had not written to its disk is in the saved memory alone; `create` and `image make` take `--cpus` (at least 2) and `--memory` (at least 2048 MiB) for the clone, the source's otherwise (`usage` below); `--display` sets the display in pixels, at 254 pixels per inch unless `@ppi` says otherwise (`usage` for a zero or a malformed size), the source's otherwise; `image install` makes a 3024x1964 display at 254 ppi unless told, a 14-inch laptop's, which macOS shows as 1512x982 points at 2x; a stopped twin gets another display by being cloned with one (`twin create b --from a --display …`); `image list` shows each image's display; `up` starts it headless with its screen and its agent on vsock; with `--wait` it answers once the guest's agent has announced itself (T57: a vsock connection to host port 7001 as it starts, which the runner refuses and marks), adds `readyMs`, and fails `timeout` after `--timeout` (default 180000) with no announcement (an agent older than this one never announces); `down` asks the guest's agent to shut down (the power button without one, the plug after 90 s, however often it is asked again; a `--force` or an `rm` meanwhile pulls it at once), saves (`--suspend`, a macOS twin only: a Linux one is `unsupported`, as the framework cannot restore its USB pointer, and so is one started with `--share`; a save that fails, as on a full disk, is `engine`, leaves no state and the twin runs on) or kills it (`--force`, which costs the next boot: a macOS guest stopped so checks its disk and boots several times slower). On a Mac without the framework, `unsupported`. No machine shares this Mac's clipboard: the guest has the console port a clipboard agent talks to, with nothing behind it, so a state saved while it was shared still restores. |

## 4. The agent protocol

- **T24** `twin guest serve` listens on `tcp://host:port` (port 0 picks one and the first line on
  stdout is `listening <url>`), `unix:<path>`, or `vsock:<port>` inside a VM. Each connection
  carries newline-delimited JSON requests and responses; ids match them. A TCP connection whose
  first line is not a JSON object is closed unanswered, so a web page that posts to the port gets
  nothing run; nothing else is checked: any program that reaches the port can ask.
- **T25** Requests: `{"id","op":"exec","argv":[…],"cwd"?,"env"?,"stdin"?,"timeoutMs"?}` →
  `{"id","exit","stdout","stderr","ms"}`; `{"id","op":"put","path","data"}` (base64) →
  `{"id","ok":true}`; `{"id","op":"get","path"}` → `{"id","data"}`; `{"id","op":"ping"}` →
  `{"id","os","arch","version"}`; `{"id","op":"permissions"}` → `{"id","accessibility","screenCapture",
  "automation"}` (T41; the agent never sends `captureWithoutPicker`, as the store it lives in is
  closed to it). A failure is `{"id","error":{"code","message"}}`. A timeout kills
  the program and answers `timeout`. A program that ended while one it started still holds its
  output (`server &`) is answered with its exit code half a second after its end, or at the
  timeout when that is sooner; what it left goes on running, and what that writes later is
  dropped. Output over 16 MiB is cut and says so (`"truncated":true`).
  The host holds an agent to this: a line longer than such an answer can be (193 MiB; the `data`
  of a `get` has no limit) is `guest`, and an agent that has not taken the request and answered it
  whole by 5 s past its `timeoutMs`, silent or not, is answered for with `timeout`. The time the
  output of an `sh` waits for its reader on the host is not counted.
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
  `twin_record_sheet` (also answering the sheet as an `image` item). Each takes the arguments of its
  command (§3) that an agent needs, named in camelCase; `twin_down` takes `how` (`stop`, `suspend`,
  `kill`), `twin_up` with `wait` waits `timeout` ms (180000 unless given) and shares no folder.
  Images are made in a terminal, and `twin_exec` with T38's shell in its `argv` stands for `sh`, and
  answers one `text` item: the exit code, the time, `stdout` and `stderr`; of a stream over 32 KiB
  the two ends, how many bytes are left out and how to read them. `twin_style` with `apply` false
  answers the plan (T28) for the twin's own OS, or for `os` when it is given.
  Each tool carries `annotations`: `readOnlyHint`, true only for one that changes nothing and reads
  or writes no file of the person's, and `destructiveHint`, true for one that may overwrite or
  remove something on this Mac or in the twin. `twin_do` and `twin_style` say in their descriptions
  which files of this Mac they use.
- **T31** `twin_screenshot` answers with an `image` content item (`mimeType` `image/png`, base64
  `data`) and a `text` item giving the size and the scale. Coordinates the click, scroll and drag
  tools take, and a screenshot's `region`, are in the last full screenshot's pixels unless `space`
  is `screen` (T9, T10).
- **T32** A failing tool answers `isError: true` with the error code and message as text; it never
  breaks the connection.

## 7. The screen

- **T33** The RFB client speaks RFB 3.8 with VNC authentication (and `None`), asks for 32-bit true
  colour, Raw encoding, and always announces the cursor and desktop-size pseudo-encodings: the
  framework's own VNC server stops the whole VM when a client does not. A desktop, or a rectangle
  of one, wider or taller than 16384 pixels is refused (`engine`), and so is one whose name is
  longer than 64 KiB. A text copied on the screen is let go as it comes, whatever its length.
- **T34** It keeps the framebuffer up to date from incremental updates and handles a desktop-size
  change. A screenshot of a twin with a live session encodes the frame it holds instead of asking
  for a new full one.
  A command, or a list of steps (T48), sends all its input in one session: when the screen closes
  that session on the way, as a phone's does when the device refuses an input (T60, T61), it fails
  with `unreachable` and sends nothing more; the next command opens a new session. A refusal of the
  very last input can come after the answer.

## 7a. The live screen

- **T68** `twin view` (§3) carries messages both ways, each `length (u32, big-endian: type and body)
  || type (u8) || body`. A type a side does not know is ignored. From twin:

  | Type | Name | Body |
  | --- | --- | --- |
  | 1 | `config` | JSON `{codec, width, height, screen: {width, height, scale, corner}, os, name, description}`: `codec` as WebCodecs names it (`avc1.64002a`), the encoded picture's size, the device's own pixels, its pixels a point and how round the corners of its glass are in those pixels (Android says it; 0 elsewhere), `description` the `avcC` record in base64. First, and again whenever any of it changes; a key picture follows it |
  | 2 | `key` | `number (u32, big-endian) || made (f64, big-endian, ms since the Unix epoch) || AVCC picture`, which decodes by itself |
  | 3 | `delta` | the same, on top of the pictures before it |
  | 4 | `said` | JSON `{kind: "ended", why}` before the stream ends with the twin, `{kind: "refused", why}` for an input the device did not take |

  To twin, JSON bodies: 16 `size` `{width, height}`, the most pixels the viewer shows; 17 `drawn`
  `{number}`, the last picture drawn, standing for all before it; 18 `pause`, 19 `resume` and 20
  `key frame`, empty; 21 `pointer` `{id, phase: "down"|"move"|"up"|"hover", x, y, button?}`; 22
  `scroll` `{x, y, dx, dy}`; 23 `press` `{down, code, key}`; 24 `text` `{text}`; 25 `button` `{name:
  "home"|"back"|"recents"|"lock"|"volumeUp"|"volumeDown"|"rotate"}`. Places and distances are shares
  of the picture, 0 to 1 from its top left corner; `button` is the browser's (0 left, 1 middle, 2
  right), `code` and `key` are `KeyboardEvent`'s, and `scroll` is signed as the browser's wheel (a
  positive `dy` shows what is below). A message over 1 MiB ends the view.
  - **The present, never a queue.** At most two pictures are out, sent and not said to be `drawn`.
    While they are, the newest change waits and the ones before it are never encoded. Pictures begin
    at once, at the device's own size until a `size` comes.
  - **A still screen costs nothing**: a picture is made when the device says its screen changed, and
    no byte is sent and no timer runs otherwise. `pause` stops the watching and lets the encoder go;
    `resume` answers with a key picture at once, changed or not.
  - The picture has the screen's shape, is never larger than the screen, a `size`, 4096 pixels a side
    or H.264's level 5.2, and has even sides. Hardware H.264 High, no reordering, key pictures only
    when one is needed: the first, after a `config`, `resume` or `key frame`.
  - A viewer has its own encoder, whose end is the viewer's. What a viewer holds down (a finger, a
    button, a key) is let go when it leaves.
  - **iOS**: the display's own IOSurface is encoded, without a copy; a device turned by `rotate` is
    shown upright. `id` 0 and 1 are two fingers; a `scroll` is a finger's drag from where the pointer
    is. `code` names the key of a hardware keyboard, the device's layout what it types; `text` the
    keyboard has no keys for goes through the device's clipboard. `recents` presses home twice.
  - **Android**: the emulator writes its pictures, scaled for the viewer, into memory it shares with
    twin. Up to ten fingers; `press` goes by `key`, `text` as `twin type` does.
  - **macOS and Linux** (`vz`): the display's IOSurface as the framework hands it over, at most 60 a
    second for macOS and 30 for Linux, which is all it makes. The guest's own pointer is not in the
    picture: the viewer's stands for it. The pointer,
    the wheel and keys go through the screen (T33); `code` names the key. The device's buttons are
    `refused`: it has none.
  - A `vz` twin whose framework does not hand its display over, or gives no picture within 2 s of the
    viewer's coming, is shown from its screen (T33) instead: the same messages, input and sizes, each
    picture encoded from what the screen says changed. `TWIN_VIEW=screen twin up <name>` starts a
    twin that is always shown so. A machine made with no display at all is `ended` or `engine`,
    saying that there is no screen to show.
  - The runner serves viewers on `vm/view.sock` (0600). A twin whose runner is of a `twin` before this
    one has none: `engine`, saying to start it again.

## 8. The plugin

- **T35** The engine comes first; the plugin is its first client, in `plugin/`, a dual package
  (Agent Plugins Extended §18.3): `plugin/.claude-plugin/plugin.json` and `plugin/plugin.json` with
  the same name `localix-twin`, version and description; `plugin/.mcp.json` and `plugin/mcp.json`
  declaring the server `twin` started by `scripts/twin-mcp` with paths passed as arguments; skills
  under `plugin/skills/<name>/SKILL.md` using only the portable frontmatter. The repository's
  `.claude-plugin/marketplace.json` lists it with source `./plugin`.
  `claude plugin validate plugin --strict` and `claude plugin validate . --strict` pass.
- **T36** `plugin/scripts/twin-mcp` finds the binary (`$TWIN_BIN`, then `twin` on `PATH`, then
  `~/.local/bin/twin`, where `install.sh` puts it, then the checkout's
  `target/release/twin`) and execs `twin mcp`; with none found it prints how to install it on
  stderr and exits 1.

## 9. Speed

- **T37** `bench/budgets.json` holds the budgets the release build meets on an Apple-silicon Mac:
  a screenshot of a held 2048x1536 frame at the default `--max` in under 60 ms, a click round trip
  under 20 ms, applying a full Raw frame of 2048x1536 under 15 ms, `twin list` with 50 twins under
  30 ms. `twin bench` measures them against a local fake screen and prints the results as JSON.

## 10. Ready

- **T57** `twin up <name> --wait` answers once the guest's agent runs commands: a `vz` guest's
  agent announces itself when it boots and the runner answers on that event, a twin somebody
  else runs is asked once; never asked again and again (LS-EVT-1). A Linux twin's agent is up
  before its desktop, so `--wait` then waits, on the screen's updates, for the panel across the
  top to be drawn, at most 8 s (an image without one is ready all the same); a macOS twin shows
  its desktop at ready already (T43). The `up` answer adds
  `readyMs`, the time from the command's start. Past `--timeout` it is `timeout` (exit 4).

## 11. Any other OS, by its screen

A machine of another OS (Windows, a BSD, anything with a VNC server) is attached by its screen
alone (T5): screenshots, clicks, typing, waits and recording (T49, made on this Mac from its
screen) work on it as on any twin. twin
installs nothing on it and runs no agent there: commands and files reach it by the person's own
means (Windows has an OpenSSH server built in). The docs page Windows by its screen (twin.localix.ai/docs/windows) says how to give a Windows VM a
VNC screen on this Mac.

## 12. Android

- **T60** `twin create <name> --os android [--from <device|twin>]` makes a twin of the `emulator`
  engine from an Android Virtual Device of this Mac or from another Android twin. The person's own
  devices (`$ANDROID_AVD_HOME`, else `~/.android/avd`) come first: without `--from`, the most
  recently changed one whose Android an SDK here holds; with none, twin's own `phone`, which `twin
  setup android` makes (T69) and `--from phone` names. The device is
  cloned copy-on-write into the twin's folder, so the person's own device is never changed and a
  clone costs no space until it differs; it keeps the device's size, so `--cpus`, `--memory` and
  `--display` are `unsupported`; an Android twin that runs or still boots is refused as a source
  (`engine`). The SDK is the first of `$ANDROID_HOME`, `$ANDROID_SDK_ROOT`, `~/Library/Android/sdk`
  and twin's own that holds the emulator, adb and the device's Android; `twin` changes nothing in
  the person's. With none, `not_found`, naming `twin setup android`. The answer is
  `{created, os: "android", from}`. `twin image install --os android` is `unsupported`: a device
  is the image.
- `twin setup android` (T69) needs no Android Studio and no Java. With a device and an SDK of the
  person's that can run it, it is ready and brings nothing. Else it brings Google's own packages
  from dl.google.com, each pinned: the emulator and adb (`tools`), Android 16 with Google Play
  (`system`), and writes a Pixel 8's configuration (`phone`). Each package keeps a list of its files,
  so one that lost some is brought again.
- `twin up <name> [--fresh] [--wait]` starts a runner that boots the device headless (no window, no
  audio), from its saved state when one waits (about 1.5 s) or cold (about 8 s), the boot read from
  the emulator's own lines, never asked again and again. A device that leaves its graphics open
  (`hw.gpu.mode` unset or `auto`) draws with this Mac's own, and offers its apps no Vulkan (`-gpu
  host -feature -Vulkan`); set to `host`, it has both; one saved by an emulator that drew another
  way is loaded as it was saved. It then starts twin's agent in the guest (the Linux agent,
  `/data/local/tmp/twin`, as Android's `shell` user, reached through a forwarded local port) and
  serves the twin's screen on a local port behind a fresh password. On a twin's first start, before
  it is ready, the device is made dark and kept awake, and its lesson in writing with a stylus is
  turned off, as it takes what is typed first; each step is best effort, written to the
  twin's log, and never stops the twin. The twin is ready once the device's screen is drawn: its
  edges not all dark, as a boot screen's are.
  The screen speaks RFB like any other: frames come from the emulator's control service (gRPC,
  token-protected, local) each time the screen changes, for as long as a client is there and 5 s
  after, a stream that ends while the emulator runs
  opened again, and a client is sent only the 64x64 tiles
  that changed since its last update; the left button is one finger (down, moved, lifted), the
  wheel turns 120 a notch, keys go by their web names and a character no key types is committed as
  text. `twin key` adds `back`, `gohome` and `power`. Every screen command and `exec`, `sh`,
  `put`, `get` work on it; `sudo` runs through `su 0`, which only a debuggable image allows;
  `style` and `--share` are `unsupported`. `record` films it on this Mac from its screen (T49).
- `twin down <name>` stops the emulator without saving; `--suspend` saves its state first (the
  next `up` loads it, once: that `up` removes it as the twin is ready, as does `up --fresh`, so
  later work is never taken back; one that fails before that keeps it for another try; a state that cannot be saved is `engine` and the twin runs on), `--force` kills it.
  `twin rm` kills and removes the clone. An emulator whose runner died is ended by the next `up`, `down` or `rm`; `down --suspend` is refused
  then, as its state cannot be saved.

## 13. iOS

- **T61** `twin create <name> --os ios [--from <device type>]` makes a twin of the `simulator`
  engine: an iOS Simulator device of Xcode on this Mac (`$DEVELOPER_DIR`, else the Xcode that
  `xcode-select` names, else the newest `/Applications/Xcode*.app`) in a device set of the twin's
  own, so Xcode's own devices are never touched; it runs the newest available iOS runtime, as the
  device type named (`iPhone 18 Pro`) or, without `--from`, the iPhone Pro with the highest
  number. `--cpus`, `--memory` and `--display` are `unsupported`. No Xcode, no iOS
  runtime (`twin setup ios` brings both) or no such device type is `not_found`. The answer is
  `{created, os: "ios", from}`. `twin image install --os ios` is `unsupported`: Xcode's runtime is
  the image.
- `twin setup ios` (T69): `xcode` is the person's, its page in the App Store the `act`, and is done
  when Xcode is whole in `/Applications`; `terms` is Xcode's licence and first launch, done through
  the system's administrator dialog, which `twin` puts up once the person said `--accept-licenses`
  (without it, `twin` waits for the licence to be accepted in Xcode); closing the dialog is `consent`.
  `system` is Xcode's own download of the iOS platform, whose size is not known before it begins.
  `xcode-select` is never changed.
- `twin up <name> [--wait]` boots the device headless (no Simulator window) and serves its screen
  on a local port behind a fresh password, as RFB like any other: frames are read from the
  device's display each time it says it changed, a client is sent only the 64x64 tiles that
  changed. The left button is one finger, keys go as a hardware keyboard's (a US layout). Text
  with a character that keyboard has no key for (Cyrillic, `ü`, an emoji) is `unsupported`, naming
  the first, before any key is sent: in `type`, with or without `--cps`, and in `do` before its
  first step. `twin key` adds `gohome` (the home button) and `power`
  (the lock button). On a twin's first start the device is made dark (best effort, written to the
  log). The twin is ready once the home screen is drawn and has been still for a second (at most
  eight), so its icons are in.
- An iOS twin has no agent: `exec`, `sh`, `put` and `get` are `unsupported`, as are `style`,
  `--share` and `down --suspend`. `record` needs none: it films the screen on this Mac (T49).
  `twin down` shuts the device down; `twin rm` removes the device with the twin's folder.
