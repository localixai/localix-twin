# Changelog

## 0.2.3 — 2026-12-22

- A new or resumed macOS twin has the right time when `twin up --wait` answers (T65). For its first
  second or two it had the time its machine was saved at, so a command sent at once could see a
  date hours or weeks old.
- The documentation says a new macOS twin is ready in about 4 s: with other work on the Mac it
  takes 3.5 to 5.5, not the 3 measured on a quiet one.

## 0.2.2 — 2026-12-22

- A new macOS twin is ready in about 3 s instead of 16 to 20 (T65): its image keeps a machine
  already booted, and the twin's first `up` resumes it. New images have it; `twin image warm
  <name>` gives it to one you have, in about 40 s and 1.5 GB of disk. While one such twin runs,
  another first started beside it boots as before.
- `twin up --share a=…,b=…` shares every folder. Only the last one reached the guest.
- `twin up --share` of a suspended twin is refused. It booted and left the saved state behind, and
  the next plain `up` resumed old memory over a disk that had moved on.

## 0.2.1 — 2026-12-22

- `install.sh` installs or updates `twin` in one line: the latest release, checked against its
  published SHA-256, into `~/.local/bin`; nothing is written when the check fails.
- `twin type` keeps every letter (T11). Keys went to the screen in one piece, faster than a guest
  reads them: on Linux 71 of 225 characters arrived, on Android a word of 52 letters was lost
  whole, and on macOS a click sent right after overtook the text, so 59 of 60 letters landed in
  the next field. Keys are now spaced (2 ms on macOS and Linux, 10 ms on Android) and the command
  waits for the app before its first key and after its last (250 ms with neither input nor a
  change of the screen, 2 s at most): on a busy Mac an app had read 20 of 60 letters when the
  next click moved the focus, and the first letter after a click went to the field before it.
- An Android twin's keys and clicks survive a broken input stream (T60). When the call that carries
  them to the emulator ended while the emulator ran on, every later `type`, `key` and `click`
  answered as done and reached nothing until the twin was restarted. The stream is opened again
  and the run's log says so.
- `INSTALL.md`: the whole setup written for an agent, from checking the Mac to a first screenshot.
- `twin up --wait` on a Linux twin answers once the desktop is drawn (T57). It answered when the
  agent was up, about 2 s earlier, so the first screenshot of the quick start showed boot
  messages. A fresh twin is now ready in 3 to 4 s.

## 0.2.0 — 2026-12-09

- Every twin records (T49): Linux, Android, iPhone, Windows and any attached screen are recorded
  on this Mac from their screen's frames, at most `--fps` a second, into the same growing MP4 with
  the acts beside it, so the live camera's film (`--camera`, `record camera`) works for them too.
  A macOS twin still records inside the guest with the cursor and click rings. Before, every twin
  but macOS answered `unsupported`.
- A macOS image keeps its user's settings: `seed.sh` wrote the Setup Assistant's file as root
  and so made `~/Library/Preferences` root's, and the user could keep no setting of their own, so
  twins showed the desktop widgets and the default Dock. The folder is the user's now, `golden.sh`
  repairs an image made before, and fails when the look's settings do not stick.
- A new macOS twin starts again: `hdiutil` came to list the image's APFS containers before the
  image's own disk, and twin took the first line, found no Data volume and refused to start.
- A saved macOS state that cannot be restored (the Mac's screen is locked) is dropped and the twin
  boots; before, every later `twin up` failed with "permission denied".
- `twin sh` on an Android twin runs `/system/bin/sh`: the agent took the device for Linux and
  asked for `/bin/bash`, which Android has not. After a resume the agent saved with the device is
  stopped first, so the one pushed now answers.
- `readyMs` and "ready in" count from the command's start (T57): an Android or iPhone twin boots
  before `up` returns, and the time after it alone read as 0.0 s.
- `twin down` of an iPhone twin whose runner died shuts its device down too, so no simulator is
  left running.
- iPhone twins (T61, §13): `twin create <name> --os ios [--from <device type>]` makes an iOS
  Simulator device in the twin's own device set, with Xcode's newest iOS; `twin up` boots it with
  no Simulator window and serves its screen, taps, swipes, a US hardware keyboard, and the home and
  lock buttons as `gohome` and `power`. Ready once the home screen and its icons are drawn. An
  iPhone twin has no agent: `sh`, `put`, `get`, `style` and `down --suspend` are `unsupported`.
- An Android twin's first start makes the device dark and keeps it awake, each step best effort and written to the twin's log; it is ready once its screen is
  drawn, not at the end of the boot.
- Android twins (T60, §12): `twin create <name> --os android [--from <device>]` copies an Android
  Virtual Device copy-on-write, `twin up` starts its emulator with no window and serves its
  screen, taps, swipes, keys and text as any twin's, and the Linux agent runs inside for `sh`,
  `put` and `get`. `down --suspend` saves it; the next `up` starts from that state in about 2 s.
- A guest's `unsupported` and `exists` reach the host as they were sent (§4): a Linux twin's
  `twin permissions` and `twin record start` failed as `guest` instead of `unsupported`.
- The plugin's launcher is `plugin/scripts/twin-mcp` (T36), out of `bin/`: claude.ai refuses a
  plugin with files in `bin/`, and `claude plugin validate --strict` fails on it.
- Any other OS, Windows included, is driven by its screen alone (T5, §11): `twin attach <name>
  --screen vnc://...` gives screenshots, clicks, typing and recording, with nothing installed in
  the guest. [Windows by its screen](https://twin.localix.ai/docs/windows) shows a Windows 11 on Arm VM under QEMU on this Mac.
- `twin wait` returns on a still QEMU screen (T16): QEMU's server says the unchanged screen size
  again and again, and each time `wait` took it for a resize and started over, so it never
  returned. The same size again is no longer change.
- `twin key <name> cmd` presses a modifier alone (T13): on Windows, the Windows key opens Start.
- Linux twins (T54, T55): `twin image install ubuntu --os linux` makes an Ubuntu 24.04 image
  with an Xfce desktop, unattended, in about a minute: Ubuntu's minimal cloud image, pinned and
  checked against its SHA-256, written as a sparse raw disk, booted through EFI with a virtio
  screen and the agent on vsock, then set up by the steps in `images/linux/` (the user `twin`
  logging in by itself, the lab's dark wallpaper, no screen blanking, notifications, updates or
  boot waits). A clone is up, agent answering, in about 1.3 s, with its own machine identifier
  and address. `twin create <name> --os linux` (and `os` on MCP's `twin_create`, where `from` is
  now optional) picks the newest image of that OS and makes `ubuntu` the first time. The `twin`
  release carries the agent for `linux-arm64`.
- `twin style apply` on a Linux twin (T56) styles its Xfce desktop: theme, wallpaper, desktop
  icons, resolution, and packages through apt.

- `twin permissions` (T41) says whether a twin of this Mac approves the agent's screen captures
  without macOS's "bypass the system private window picker" question (`captureWithoutPicker`),
  which no synthetic click answers. A twin started by a `twin` older than 0.1.0 and running since
  says `not approved`, and names the fix: stop it and start it again, which writes the approval.

## 0.1.0 — 2026-12-04

- `twin record start|stop|status` (T49, T50): the twin's main display as video into a new file in
  a folder on this Mac, `<twin>-<UTC time>.mp4`, captured inside the guest by its agent
  (ScreenCaptureKit at the display's pixel size, up to 120 frames a second, the cursor drawn or
  not, H.264 or HEVC) and streamed as fragmented MP4 over the agent's connection, so the file
  grows as it records and a recording cut off still plays. A still screen's picture is written
  again twice a second, so the file grows while nothing moves; the video's time starts at its
  first frame. MCP: `twin_record_start`, `twin_record_stop`, `twin_record_status`.
- The live camera (T51): while a recording runs, every pointer event, press and typing `twin`
  sends to that twin is kept, and becomes `<video>.acts.json` beside the video, timed from the
  video's first frame. `twin record camera <video> [--zoom z] [--aspect source|16:9|9:16|1:1]`
  films the recording again into `<video>-camera.mp4`: in close about 0.65 s before a press or
  typing, after the pointer when it leaves the middle of the frame, back out when quiet, each
  move on a critically damped spring, at a constant 60 frames a second. `record start --camera`
  makes the film when the recording stops; `--clicks` draws a ring on each press. MCP:
  `twin_record_camera`, `camera`, `zoom`, `aspect`, `clicks` on `twin_record_start`.
- The live camera, smoother and sharper (T51): the zoom eases in on a two-stage spring so it
  starts without a jolt and is in by the press; while text is typed it frames the line that
  grew (found from the video's frames before, during and after; a title, a results list or an icon
  beside it left out) instead of the pointer, and a single key no longer moves it; the picture
  is scaled with a Lanczos filter and sharpened as much as it is enlarged. `--preset short|demo|
  square|screen` names a lens, `--from` and `--to` film a part, `--out` names the file. MCP:
  `preset`, `from`, `to`, `out` on `twin_record_camera`.
- The live camera holds still and cuts dead time (T51): presses near each other in time and place
  are one shot, filmed from their middle; a key shows what it changed (an app that opened, a
  panel), only as close as shows all of it; stretches where nothing is done and the screen stands
  still are cut down to a breath, the camera decided on the film's own time so it never jumps at
  a cut. `--keep-pauses` (MCP `keepPauses`) keeps them.
- Ready on a twin from any image (T53, T43): `up --wait` and `record start` replace a guest agent
  older than this `twin` (its protocol is in `ping`), its permissions kept; the agent's screen
  captures are approved on the disk, so macOS never asks to "bypass the private window picker";
  the "App Background Activity" alert is turned off and closed, and alerts are closed before
  every recording.
- `twin record sheet <video>` (T52): frames spread over any video in one PNG with their times, to
  check a recording or a film without playing it. MCP: `twin_record_sheet`, which also shows it.
- The plugin's `record-a-demo` skill: the recipe from scene to finished cuts, with step templates
  (`click-and-type`, `tour`, `drag`).
- Driving for a recording (T46 to T48): `twin move`, `--glide ms` on `click` and `drag` (an
  eased path from where the pointer was, a step every 1/60 s), `type --cps n` (a person's pace,
  the same text always the same rhythm), and `twin do`, a list of steps in one screen session.
  MCP: `twin_move`, `twin_do`, `glide` and `cps` on the existing tools.

- One image for every twin: `twin image install tahoe` downloads macOS and makes it ready with
  nobody at the screen (T12, T43): the user `twin`, automatic login, Setup Assistant done, the
  agent at login with Accessibility, Screen Recording and Automation allowed, the golden
  settings, the developer tools, the services nobody at the screen uses off, a Retina 3024x1964
  display and 4096 MiB. `--bare` keeps macOS as Apple installs it, and
  `twin image prepare <name> --from <bare>` makes the ready image from one. The golden, dev and
  lean images are gone; their scripts are the steps of this one.
- The ready image is booted once more until its desktop is drawn (the Dock with its icons), so a
  clone's first boot shows its desktop as soon as its agent answers, not 25 to 40 s later; and the
  "Software Update Available" notice, with its badge on System Settings, is cleared and the
  follow-up store locked, since macOS 26 scans for updates two minutes after every boot whatever
  its settings say.
- A style profile's `services` turns a service the image turned off back on in one twin
  (`spotlight`, `siri`, `photos`, `widgets`, `suggestions`, `home`, `calls`, `intelligence`,
  `timeMachine`), through the image's own `lean.sh on` (T45).
- The agent's privacy grants name it by its signing identifier, `ai.localix.twin`, so an agent
  rebuilt and signed the same way keeps them.
- `twin guest display [--set WxH] [--dry-run]`, inside a macOS guest: the display's modes in
  points and pixels with their scale, and the HiDPI pick (T44). A style profile's `resolution`
  goes through it, so a guest needs no developer tools for it; the Swift setter is gone.
- A style profile's `resolution` takes the HiDPI mode of those points when the display has one,
  never its blurry 1x twin (T42).
- `--display <width>x<height>[@ppi]` on `create`, `image make` and `image install` (254 ppi unless
  told); a new install's display is 3024x1964 (1512x982 points at 2x, a 14-inch laptop's), was
  1920x1200 at 144 ppi. `image list` shows each image's display.
- `twin permissions` and the MCP tool `twin_permissions`: whether the guest's agent may use
  Accessibility, Screen Recording and Automation of System Events and Finder, read without a
  prompt (T41). `images/macos/permissions.sh` asks for all of them in one go while an image is made.
- `images/macos/golden.sh` turns off the agent that posts "App Background Activity" banners and
  clears the ones already shown, which stayed in every screenshot until clicked.
- Screenshot regions are read in the last full screenshot's pixels, like clicks (`--space screen`
  for screen pixels), and a region shot no longer becomes the click space. A click answers the
  space it read (`space`), and a last shot of a screen of another size is refused instead of
  landing in the wrong place.
- `twin put` and `twin get` copy a directory whole: modes, links and an app's signature kept,
  extended attributes such as quarantine left behind.
- `twin`, one binary: the command line, `twin mcp` and `twin guest serve` (docs/CONTRACT.md).
- The `attach` engine: twins reached by a VNC screen and an optional agent.
- Screenshots as PNG with a region, a scale or a longest side, mapped back for clicks.
- Clicks, wheel, drags, typing with Shift where a US layout needs it, key chords, waiting for a
  still screen. A blinking or fading caret does not keep the screen from being still.
- Modifier keys follow the screen: Command is Alt_L on Apple's Virtualization screen, Super
  elsewhere.
- The agent: programs with timeouts and capped output, files in and out, over TCP or a unix socket.
- Style profiles planned per guest OS (macOS, Linux) and applied through the agent.
- `twin bench` and its budgets.
- `twin list` is a table of every twin's state (ready or still booting), image, size, IP address
  and uptime; `twin show` is one twin in full: also its display, disk, MAC address, process,
  creation time, a saved state, screen and agent. `--json` gives the same under `machine`.
- MCP tools for the whole life of a twin: `twin_show`, `twin_create`, `twin_rm`, `twin_images`
  besides list, up and down.
- The `vz` engine, on Apple's Virtualization framework: `image install` from Apple's restore image
  (downloaded once, resumed when cut), `image make` from another image, a twin or a Tart VM,
  copy-on-write clones, `up` headless with the screen on VNC and the agent on vsock, `down` to
  stop, save or kill.
- `twin guest serve --listen vsock:<port>` inside a VM.
- `twin sh`: a command line in the guest's login shell, its output streamed, standard input
  passed, `--cwd`, `--env`, `--sudo`, `--timeout`; Ctrl+C on the host kills it in the guest.
  About 7 ms a command on a macOS twin.
- `twin down` asks the guest's agent to shut the system down; the power button, which a macOS
  guest answers with a dialog, only when there is no agent.
- `twin help` (also with no command, `--help`, `-h`): the commands, the docs, the source and how to
  support the project.
- `--help` ends with a line about who makes it and where to buy us a coffee.
- The golden image lets twin control System Events (styling needs it), hides the desktop widgets
  and the click-to-show-desktop tip, and has the lab's wallpaper (the LOCALIX wordmark over dark
  ribbons, 6144×3840); the developer and lean images take it too.
- A site in `site/` (twin.localix.ai, not published yet): the landing and seven docs pages, made
  from the lab's site template, with a recorded demo and a real screenshot of a twin.
- `twin image install` removes the restore image it downloaded (about 18 GB) once the image is
  made; `--keep-ipsw` keeps it for the next install.
- `twin up --wait`: back once the guest's agent runs commands, about 20 s from a cold boot. The
  agent announces itself to the host over vsock as it starts and the runner hears it; nothing
  polls. MCP `twin_up` takes `wait`. An image's agent older than this never announces: put this
  `twin` in it.
- `twin create` and `twin image make` take `--cpus` and `--memory`: a clone or an image of
  another size from the same disk. `twin image install` defaults to 4096 MiB (was 8192): a twin
  holds its memory plus about 1.5 GB of the host while it runs.
- `images/macos/lean.sh`: Siri, Spotlight indexing, widgets, photo and media analysis,
  suggestions and Time Machine off; the host's processor in the first minute of idle went from
  about 10% to 2–6%.
- `images/macos/golden.sh` and `dev.sh`: the steps from a fresh install to a golden image and to
  one with Homebrew, git, Node, pnpm, Bun, Python and uv.
- A plugin for Claude Code and for clients of the Agent Plugins core, with two skills, in
  `plugin/`: a client of `twin`, with no logic of its own.
