---
name: drive-a-twin
description: See and drive a twin (a virtual or remote machine reached over VNC) with the localix-twin tools - take a screenshot, click and type in its pixels, wait until the screen settles, run commands inside. Use when a task needs a desktop app checked on screen, a GUI flow walked through, or work done on a machine apart from this one.
---

# Drive a twin

A twin is a machine you can see and steer without touching the person's own screen. The tools
are `twin_*` from the `twin` server of this plugin, one for each `twin` command you need. There is
none for making an image or for sharing a folder of the Mac: those are commands for a terminal.

## The loop

1. `twin_list` to find the twin: each with its state (`running, ready`, `running, booting`,
   `stopped`), image, size, IP address and uptime; `twin_show` gives one twin in full. If there is
   none, make one: `twin_images`, then `twin_create` from an image and `twin_up` with `wait: true`.
   With no image at all, ask the person to run, once, in a terminal: `twin image install tahoe`
   (Apple's download, then about eight minutes with nobody at the screen), and create twins `--from
   tahoe`. A Linux twin needs nothing from the person: `twin_create` with `os: "linux"` makes the
   Ubuntu image itself in about 45 seconds the first time. An Android twin, `os: "android"`, copies
   the person's newest Android Studio device, or the phone `twin setup android` brings; with
   neither, ask the person to run that command in a terminal, as Google's terms are theirs to
   accept. `twin_click` taps, `twin_drag` swipes, `twin_key` takes `back`, `gohome` and `power`, and
   `twin_exec`, `twin_put` and `twin_get` work in the device. An iPhone twin, `os: "ios"`, needs
   Xcode with the iOS platform (`twin setup ios` brings what is missing); it is driven by its screen
   alone (no `twin_exec`, no files), `twin_key` takes `gohome` and `power`, and typing covers a US
   keyboard. Both are ready in about 10 seconds. A machine somebody else runs, Windows included, is
   recorded with `twin_attach` (`vnc://:password@host:port`, and `agent` if it runs `twin guest
   serve`); see below.
2. `twin_screenshot` first, always. Read the picture before acting: it is the only truth about
   what is on the screen. It is at most 1568 pixels on its longer side.
3. Act in that picture's pixels: `twin_click` (x, y as seen in the image), `twin_type` for text,
   `twin_key` for keys and chords (`return`, `cmd+t`, `cmd+shift+4`), `twin_scroll`, `twin_drag`.
4. `twin_wait` after anything that animates or loads: it returns once the screen has been still
   for `idle` ms, so there is no guessing how long to sleep.
5. `twin_screenshot` again to check the result. Never report a step done that you have not seen.

Use `region` to look closely at a small part: give it in the last full screenshot's pixels, the
same numbers you would click. A region shot is only for looking; clicks stay in the last full
screenshot's pixels, and each click says which space it read. After the resolution changes, take
a full screenshot again before clicking. Use `space: "screen"` only when you have screen pixels
from elsewhere.

## Recording a demo

1. Set the scene first (apps open, windows placed, nothing else on screen), `twin_wait`, then a
   screenshot to check it.
2. `twin_record_start` with `to`, a folder on this Mac; it answers with the file's path once the
   first bytes are written. Add `camera: true` (and `aspect`: `16:9`, `9:16` or `1:1`, `zoom`
   1 to 4) for a second, livelier film that comes in where you click and type, and `clicks: true`
   to draw a ring on each press.
3. Act in one `twin_do` call, so the rhythm is even: `click`, `move` and `drag` with `glide`
   (600 to 1200 ms reads as a hand), `type` with `cps` (12 to 16 reads as a person), `pause`
   between beats. A step without `glide` jumps.
4. `twin_record_stop` answers once the file is whole: its path, bytes, ms and frames, the acts
   file beside it and, when asked, the film. The camera follows what twin did, so act through
   twin's tools while recording. `twin_record_camera` films the same recording again with another
   preset, zoom, shape or part; the recording never changes. `twin_record_sheet` shows a video's
   frames in one picture. The `record-a-demo` skill has the whole recipe and step templates.

## When the person wants to use it themselves

`twin open <name>` in a shell of their Mac opens the twin's screen in a window, for their own mouse
and keyboard; it starts a stopped twin first. Open it only when they ask: it comes up over their
work. You can keep working beside it, but you share one pointer, so let them finish.

## When you are done

`twin_down` stops a twin you started, `twin_rm` throws away one you made. Name a twin you make
after its task (`checkout-test`, not `test-1`) and remove only those names: `twin_list` does not say
who made a twin. Leave the person's own twins as you found them. A Mac runs
at most two macOS virtual machines at once (Linux, Android and iPhone twins do not count): when
`twin_up` says the limit is reached, `twin_list` shows which of yours run. `twin_down` with
`how: "suspend"` saves a running macOS or Android twin, and the next `twin_up` resumes it in
about 2 to 3 seconds.

## Windows, and any other system

twin does not install or run Windows: the person runs it in a VM with a VNC server, and twin
attaches its screen. The whole setup is at https://twin.localix.ai/docs/windows (Windows 11 on
Arm under QEMU on this Mac); point the person there when they want a Windows twin and have none.

- **Setting it up.** The person downloads Windows 11 for Arm64 from Microsoft and `virtio-win.iso`,
  and starts the machine with the page's `start.sh`. From then on you can do the rest through the
  screen: `twin_attach` with `screen: "vnc://:<password>@127.0.0.1:5905"`, then walk Windows Setup
  with screenshots, clicks and keys as the page says (no product key; the Shift+F10 commands that
  skip the TPM check and the network; a local account; the virtio drivers with `pnputil`). Ask
  before you choose an account name or password for them.
- **What works.** Every screen tool: `twin_screenshot`, `twin_click`, `twin_type`, `twin_key`,
  `twin_scroll`, `twin_drag`, `twin_wait`, `twin_do`. `cmd` alone is the Windows key:
  open an app with `twin_key` `cmd`, `twin_type` its name, `twin_key` `return`, then `twin_wait`.
  `ctrl+c`, `ctrl+v` and `alt+f4` are Windows' own.
- **Typing.** Only ASCII reaches Windows, and only right when its keyboard layout is English
  (US): on another layout some symbols come out wrong (on UK, `@` as `"`). Check typed text on a
  screenshot. Text in another alphabet goes in as a file over SSH.
- **What does not.** No twin agent runs in Windows: `twin_exec`, `twin_put`, `twin_get`,
  `twin_style` and `twin_permissions` do not reach it, and `twin_up` and `twin_down` do not
  start or stop it (the person's `start.sh` does). For commands and files, use your own shell
  with `ssh -p 2222 <user>@127.0.0.1` and `scp -P 2222` when the person has turned on Windows'
  OpenSSH server as the page says; otherwise do it on the screen.

## Commands inside

When the twin has an agent, `twin_exec` runs a program (an argv, never a shell string unless you
mean one), `twin_put` and `twin_get` move files or whole directories (an app bundle keeps its signature).
Before scripting other apps or capturing the screen from inside, `twin_permissions` says whether
the agent may: Accessibility, Screen Recording, Automation of System Events and Finder. Prefer them over typing into a terminal: they
return the output and the exit code.

## Opening apps and reading text

Open an app with `twin_exec` and `open -a TextEdit` (or `open -b <bundle id>`), not through
Spotlight: a fresh twin's Spotlight may not have indexed its apps yet, and its results shift
while it does. Type only after the app's window is on screen: `twin_wait`, then a screenshot.
To check text you typed, read it from the app where you can (`osascript` through `twin_exec`)
as well as from the picture: a screenshot can hide a stray space.

## Permission prompts inside

The first time a twin's agent scripts an app (styling does, through System Events), macOS in the
twin asks whether it may. That dialog is on the twin's screen, not the person's: take a
screenshot, click its Allow button, and the step that waited goes on. A twin made from a prepared
image has these answered already.

A twin of a prepared image shows no "App Background Activity" banner. If one is at the top
right anyway (an image made before, or a new agent build), click it to open the stack, then click
**Clear** beside its title before a screenshot someone will see.

## When something fails

Each failure names its code: `unreachable` (the screen or agent does not answer: is the machine
up?), `auth` (wrong VNC password), `timeout` (the screen kept changing; take a screenshot to see
why), `not_found` (no such twin). Say plainly what failed and what you saw.
