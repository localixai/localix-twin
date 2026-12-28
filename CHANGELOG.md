# Changelog

## 0.4.0 — 2026-12-28

- `twin setup linux|android|ios` brings what a system needs, step by step, and shows how far it is
  (T69). With `--json` it says its whole state on a line each time it changes, for a program that
  shows it. Run it again after a cut, a deleted file or an update and it brings only what is missing;
  `--check` only looks. Before, the first Linux twin downloaded Ubuntu for minutes without a word to
  such a program.
- Android needs no Android Studio and no Java (T60, T69). `twin setup android --accept-licenses`
  brings Google's emulator, `adb` and Android 16, about 2.4 GB, into twin's own folder and makes a
  phone. If you have an Android Studio device, twin copies it as before and changes nothing in your
  SDK; it is now the newest device that an SDK on this Mac can run, not merely the newest.
- `twin setup ios` waits while you get Xcode from the App Store, has its license accepted in
  macOS's own administrator dialog, and downloads iOS (T61, T69).
- `twin doctor` says what is wrong with your twins, such as one still run by the `twin` before an
  update or one whose Android is gone, and `--fix` mends it (T70).
- `twin view` shows a macOS or Linux twin on a macOS whose framework does not hand its display over
  (T68). It failed with "its framework has no display to look at"; the pictures now come from the
  twin's own screen. A machine made without a display says so in its own words.
- An Android twin starts on a Mac that never had Android (T60): it never got ready, as the
  device trusts no adb key made after it started. The keyboard's lesson in writing with a stylus no
  longer takes what is typed first.
- A phone that does not boot says why in the emulator's own words, not the path of a log. The phone
  `twin setup android` makes has a disk of 8 GB, and the room for it is looked at before the download.
- `twin prune` also lists Android packages that did not get into place (T66).

## 0.3.0 — 2026-12-25

- `twin view <name>` gives a running twin's screen as a live H.264 stream on standard output and
  takes input on standard input (T68), for a program that shows the twin in a window of its own.
  The Mac's hardware encodes each picture the moment the device draws it, at the size the viewer
  shows. At most two pictures are on the way, and a still or hidden screen costs nothing.
- An Android twin draws with the Mac's own graphics (T60). Without a window the emulator fell
  back to drawing in software: about 20 pictures a second on more than three cores. Its apps are
  offered no Vulkan then, which could end the emulator; a device you set to `hw.gpu.mode=host`
  keeps it, and one set to any other mode keeps that. A twin suspended by an older `twin` still
  resumes as it was. Its screen is read only while somebody looks.
- `twin open` shows an iPhone and an Android twin too (T67). Screen Sharing speaks an older version
  of the screen's protocol to anything that is not a Mac, and asks for pixels in an order of its own;
  twin refused both, and the window said that the connection failed. Other VNC viewers are served so
  as well.
- The first tap or key after a minute without any reaches an Android twin (T60). The emulator hangs
  up on an idle input stream and the event that found out was lost, while `twin` said it was done.
- An iPhone twin takes one finger where it took two: every touch came with a second one in the
  screen's corner (T61). While nobody looks at its screen, its pictures are no longer copied.
- `twin open <name>` opens a twin's screen in a window on your Mac, so you can use it with your own
  mouse and keyboard (T67). It starts the twin if it is stopped. The window is macOS's own Screen
  Sharing, so there is nothing to install.
- `twin prune` lists what interrupted installs left on the disk, up to 18 GB at a time, and
  removes it with `--yes` (T66). Never a twin, an image or a restore image kept with `--keep-ipsw`;
  what may be in use now, by an install of an older `twin` too, is named and left alone.
- A newly made macOS image takes no password over SSH (T43): every image has the user and
  password `twin`, so anything that reached the guest's network could log in. Add your key with
  `twin sh` to keep using `ssh`. Images and twins made earlier are unchanged until made again.
- `twin_up` takes `timeout`, how long `wait` may take, as `twin up --timeout` does (T30).
- `twin_exec` gives an agent the output once, not twice, and of a stream over 32 KiB its two ends,
  saying how much was left out and how to read it (T30). A long build log filled the agent's
  memory: up to 16 MiB a stream, twice over.
- `twin down` and `twin rm` of a twin that is recording end the recording first and say where the
  video is (T49). The machine went away under it, so the zoom data was lost and nothing said so.
  A guest that hangs does not hold them up.
- One twin with a broken or unreadable record no longer fails `twin list` and `twin_list` (T6).
  It is a row `unknown` with the reason (`error` in `--json`), and the others are listed.
- `twin up` of a suspended macOS twin while the Mac's screen is locked now fails and says to unlock
  it or pass `--fresh`, and the saved state stays (T65). It dropped the state and booted, so what
  was open in the twin was lost without a word to the caller.
- A macOS twin with a program left running no longer stops answering when its agent is replaced by
  a newer `twin` (T53): `up --wait` failed with `timeout` and no command reached the guest until a
  restart. The older agent now stays, `twin` says so, and the first `up --wait` after a `down`
  replaces it. The new agent hands its socket to no program.
- A virtual machine no longer shares this Mac's clipboard (T12). Every `vz` twin could read what
  you had copied, a password included, and write to it. A twin suspended by an older `twin`, and an
  image's warm start, still resume. To move text, use `twin type`, `put` or `get`.
- An Android twin suspended once no longer goes back to that moment at every later `up` (T60). The
  saved state stayed on the disk after it was loaded, so apps installed and files written since
  were lost at the next start. It is now loaded once and removed as the twin is ready; `up --fresh`
  removes it too. An `up` that fails before that keeps it, so another try resumes. Without the Linux
  agent `up` now fails before it starts the emulator.
- `twin do` refuses an option that `wait` or `screenshot` does not take (T48). `{"screenshot":
  {"out": "a.png"}}` answered as done and wrote no `a.png`; the option is `o`.
- A screen session on an Android or iPhone twin ends when the device refuses an input (T60, T61). It
  stayed open: later clicks and keys were answered as done and reached nothing, and screenshots
  showed the last picture held. The next command now opens a new session.
- `twin type`, a gliding `move`, `click` or `drag`, and `twin do` fail with `unreachable` when the
  screen closes their session on the way (T34, T48). The rest went to a new session, so `type --cps`
  answered the whole count with a character missing, and a drag went on without its press.
- A command that ends leaves no thread and no socket behind in an Android or iPhone twin's runner;
  after a few hundred commands the twin's screen could stop answering.
- An Android twin's screen survives a broken frame stream (T60). When the call that brings frames
  ended while the emulator ran on, the screen showed its last picture or answered nobody until the
  twin was restarted. The stream is opened again and the run's log says so.
- An Android emulator whose runner died is ended by the next `twin up`, `down` or `rm` (T60). It ran
  on with its memory, `down` answered as done and `rm` deleted the device under it. An `up` that
  fails after the emulator started leaves none behind either.
- `twin type` refuses text an iPhone twin cannot type, before the first key (T61). Characters a US
  keyboard has no key for were dropped one by one and the answer said the whole text was typed.
  `type --cps` and `twin do` refuse it too, `do` before its first step.
- A recording of a Linux, Android or iPhone twin ends when the Mac's disk is full, and `twin record
  stop` says so (T49). It went on with a hole in the file and answered as a success. A recording
  that ended by itself, for any reason, now gives that reason at the next `record stop` instead of
  "is not recording", and one whose recorder was killed names the file it left. A `record start`
  that fails, on a stopped twin for one, no longer leaves an empty video in the folder.
- `twin up` follows no link when it writes the agent's capture approval onto a stopped macOS disk
  (T41). A disk made by somebody else, or cloned from a twin that ran hostile code, could point that
  path at a file of this Mac, which was then overwritten. Such a disk now starts without the
  approval, and the twin's log says why.
- Another account of the same Mac can no longer read a twin's record (T2). `~/.localix-twin` and
  `twin.json`, with the password of a running twin's screen, were open to every local user. The home
  is now its owner's alone, one an older version made included; a `TWIN_HOME` you made keeps its
  mode, and the records in it are closed, an older version's when a command next reads them.
- `twin rm` removes a twin that an interrupted `create` or `rm` left without its bundle or its
  record, or whose record cannot be read (T4). It answered `not_found` or an error while `create`
  said the name was taken.
- `twin create` and `twin image make` refuse a suspended twin as their source, and `twin create`
  an Android twin that runs or still boots (T12, T60). The copy silently lost what was
  only in the saved memory, or took disks in the middle of a write.
- `twin exec` and `twin sh` answer when their command ends, even when it left a program running
  (`npm run dev &`) (T17, T25, T38). They waited for that program too, past `--timeout`, and in
  `twin mcp` every later call waited behind them. The program goes on running. The mend is in the
  agent inside the twin, so what you already have gets it like this:
  - Linux: the image needs making again. `twin image rm ubuntu`, and the next `twin create --os
    linux` makes it. Linux twins you have keep the old agent; in them, send the program's output to
    a file: `npm run dev >/tmp/dev.log 2>&1 &`.
  - macOS: a twin's agent is replaced at its next `up --wait` or `record start`, which cuts a
    command running in it at that moment. A new twin of an image you have goes through this at its
    first `up --wait`, and so takes longer than the usual 4 s, until you run `twin image warm
    <name>` once.
- A web page can no longer run a command through an agent that listens on TCP (an Android twin's, or
  `twin guest serve --listen tcp://…`) (T24). The agent answered the lines of an HTTP request with
  errors and ran its body; a connection that does not begin with a request is now closed. Programs
  that reach the port still can.
- A guest's agent can no longer hold `twin mcp` past a call's `timeout`, or fill the Mac's memory
  with an answer that does not end (T25). Nor can an attached screen fill it (T33): one that says it
  is wider or taller than 16384 pixels, or sends a name without end, is refused, and a text copied on
  it is no longer held.
- A suspend that fails no longer kills the twin (T12). When the Mac's disk was full, `twin down
  --suspend` answered an error that read as "it still runs", and the machine went as if its plug had
  been pulled, unsaved work with it. The twin now runs on and no half-written state stays. A twin
  started with `--share`, whose state can never be saved, met this every time: it is now refused as
  `unsupported` before anything is touched. An Android twin whose state is not saved runs on too
  (T60): it was killed, and `down` answered as done.
- `twin down --force` and `twin rm` work while a macOS or Linux guest is slow to shut down, one that
  asks to save a document, say (T12). They failed with "the machine is shutting down", and every
  try started the 90 s before the plug is pulled over.
- A twin whose runner died (the Mac restarted with it up, a crash) no longer reads as running when
  another program has got the runner's process number, or when `twin mcp`, which started it, still
  runs (T4). `up` then started nothing, and `down`, `down --force` and `rm` failed until a file was
  deleted by hand.
- `twin up` repeated while a twin still starts waits for that start (T4). It started a second runner:
  on an iPhone twin both served the device and nothing could stop the first. `twin down` in that
  time answered as done and the twin came up afterwards; it now waits and stops it, and `--force`
  and `rm` end the start, one that still prepares the disk included.
- `twin down` answers once the twin counts as stopped (T4). For an instant after the answer it still
  read as running, so an `up` or a `create --from` right behind it could do nothing or be refused.
- `twin image install`, `prepare`, `warm` and the first `create --os linux` work again after one that
  was cut (T12, T54). It left its machine running and every retry failed with "a twin named
  ubuntu-prepare exists"; what it left is now removed and the work goes on, `image install` of
  macOS from the installed `<name>-bare`. A twin or an image you made under such a name stays, and
  so does a `<name>-bare` you name with `--from`. An install that goes on refuses a `--disk` or an
  `--ipsw` the bare image was not made with, and takes `--cpus`, `--memory` and `--display`.
- Two commands that make the same image no longer spoil each other's work (T12, T55). Both wrote
  one download and one folder. The second now waits, and a second `create --os linux` uses the
  image the first one made.
- A cut macOS install no longer leaves up to 18 GB on the disk for good (T12). Its download is
  removed before one of a newer macOS, a failed install says the path and size of what stays, and a
  download that is no restore image is not kept to fail every later install. One kept with
  `--keep-ipsw` is never removed, by a later install without the flag either.
- A half-made image is not listed by `twin image list` and `create --os macos` no longer picks it
  (T12).
- Each MCP tool says whether it only reads and whether it may destroy something (T30), so a client
  can ask before `twin_get` and not before `twin_screenshot`. `twin_do` and `twin_style` say which
  files of this Mac they use, and `twin_exec` how to run a command line.
- `--help` and `-h` work after any command (T39). They were an unknown flag. An unknown command now
  names every command there is, `image`, `record`, `sh`, `move` and `do` too, and `twin help` shows
  every flag, `up --fresh` and `image install --os linux` among them.
- The plugin finds a `twin` that `install.sh` put in `~/.local/bin` when that folder is not on the
  `PATH`, as in a client started from the Dock (T36). With none found it gives the install command.
- `twin create` of a phone with `--cpus`, `--memory` or `--display` is `unsupported` (T60, T61), and
  `--from` an Android twin with another `--os` is `usage` (T55). Both were dropped without a word.
  So is any other image or twin of another OS: with a phone on either side the answer was that
  there is no such device, or no such twin.
- `twin_style` with `apply` false shows the plan for the twin's own OS (T30). It showed macOS's for
  a Linux twin.
- `twin_up` with `wait` counts the time a phone takes to boot (T30); it said "ready in 0.0 s".
- The skill for driving a twin tells an agent to name a twin after its task and to remove only those
  names, as nothing in `twin list` says who made one.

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
