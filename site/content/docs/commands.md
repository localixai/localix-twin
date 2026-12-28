# Commands

Every command of `twin`, grouped by what it works on: twins, images, the screen, commands in the twin, style.

## Every command

Every command takes `--json`: then standard output holds exactly one JSON value, and a failure is
`{"error":{"code":"…","message":"…"}}` with a non-zero exit. Without it the output is for people.

### Exit codes

| Code | Means |
| --- | --- |
| 0 | It worked. |
| 1 | The operation failed. |
| 2 | A usage error: an unknown command or flag, a bad value. |
| 3 | The twin does not exist. |
| 4 | A timeout. |

The error's `code` says more: `usage`, `not_found`, `exists`, `invalid_name`, `unreachable`,
`auth`, `timeout`, `engine`, `guest`, `unsupported`, `consent` (terms that are yours to accept).

`twin setup --json` is the one command that prints several values: a line of JSON for each state.

## What a system needs

- `twin setup <linux|android|ios> [--check] [--accept-licenses]`: brings what twins of that system need on this Mac, step by step, and only what is missing. Stop it whenever you like: the next run goes on from there. `--check` only looks, in a moment and without the network. Google's and Apple's terms are yours to accept: `--accept-licenses` says that you do. See [Android](android.md) and [iPhone](ios.md).
- `twin doctor [--fix <id> [--accept-licenses]]`: what an update, a deleted file or a crash left wrong with your twins, such as one still run by the version before, and what mends it. `--fix` mends the one you name.

## Twins

- `twin create <name> --from <image> [--cpus n] [--memory MiB] [--display WxH[@ppi]]`: a new twin, a clone of the image, with a new network address. `--display` gives the clone another display, in pixels at 254 ppi unless `@ppi` says otherwise.
- `twin create <name> --os macos|linux|android|ios [--from …]`: a twin of that system, from its newest image (Linux makes the `ubuntu` image the first time; `twin setup` does that and the rest ahead). For `android`, `--from` names an Android Virtual Device ([Android](android.md)); for `ios`, a device type such as `iPhone 17` ([iPhone](ios.md)).
- `twin up <name> [--wait] [--timeout ms] [--share name=path[:ro],…] [--fresh]`: starts it. With `--wait`, returns once the guest's agent is up (default limit 180 s). `--share` gives the guest folders of the host; a suspended twin cannot take them. `--fresh` boots the twin from its disk and drops a state `--suspend` saved.
- `twin down <name> [--suspend|--force]`: asks the guest to shut down; after 90 s without an answer, stops it. `--suspend` saves a macOS or Android twin as it runs, and the next `twin up` resumes it in 2 to 3 s. `--force` stops it at once, and the next boot is slower for it.
- `twin open <name>`: opens the twin's screen in a window on your Mac, for you to use with your own mouse and keyboard. A stopped twin is started first. The window is macOS's Screen Sharing; close it when you like, the twin keeps running.
- `twin view <name>`: the screen live on standard output as H.264, and input on standard input, for a program that shows the twin in its own window. The twin has to be running. A still screen sends nothing. The messages are described in [the contract](https://github.com/localixai/localix-twin/blob/main/docs/CONTRACT.md), T68.
- `twin list`: a table of every twin: its state (`running, ready`, `running, booting`, `stopped`, `unknown`), engine, OS, image, CPUs, memory, disk size, IP address and uptime. A twin whose record cannot be read is listed as `unknown` with the reason.
- `twin show <name>`: one twin in full: also its display, the disk's allocated blocks, MAC address, process, when it was made, whether a suspended state waits, its screen and agent. With `--json` both give the same facts under `machine`; times are seconds since the Unix epoch.
- `twin rm <name>`: stops a running twin and deletes it.
- `twin attach <name> --screen <vnc-url> [--agent <url>] [--os macos|linux]`: records a machine twin did not start: any VNC screen, and an agent if it runs `twin guest serve`.

## Images

- `twin image install <name> [--bare] [--ipsw file] [--disk GiB] [--cpus n] [--memory MiB] [--display WxH[@ppi]] [--keep-ipsw] [--timeout ms]`: installs macOS from Apple's restore image (the newest for this Mac, or the file given) and makes it the ready image every twin starts from, with nobody at the screen; see [Images](images.md). `--bare` keeps it as Apple installs it. The display is 3024x1964 at 254 ppi (a 14-inch laptop's Retina) unless told. The download is removed afterwards unless `--keep-ipsw`.
- `twin image install <name> --os linux`: makes a Linux image from Ubuntu's cloud image, with the same flags but the two about the ipsw; see [Linux](images.md#linux).
- `twin image prepare <name> --from <bare image> [--memory MiB] [--display WxH[@ppi]] [--timeout ms]`: makes the ready image from a bare install, which stays as it was.
- `twin image make <name> --from <twin|image|tart-vm-folder> [--cpus n] [--memory MiB] [--display WxH[@ppi]]`: saves a stopped twin as an image.
- `twin image warm <name> [--timeout ms]`: gives a macOS image its quick start: the machine is booted once and saved as it runs, and a new twin's first `twin up` resumes it in about 4 s instead of booting. `image install` and `image prepare` do it themselves; an image saved with `image make` has none until then.
- `twin image list`, `twin image rm <name>`: the images, and removing one.
- `twin prune [--yes]`: lists what interrupted installs left on the disk (cut downloads, half-made images, Android packages not yet in place) with their sizes; `--yes` removes them. It never removes a twin, an image or a restore image you kept, and it names and leaves alone what an install may be using now.

## Screen

Coordinates are in the last full screenshot's pixels by default (`--space shot`), so an agent
clicks where it saw a thing; `--space screen` takes the screen's own pixels. A shot with
`--region` is a close-up to look at and never changes that space; a click answers the screen
pixel it pressed and the space it read.

- `twin screenshot <name> [-o file] [--max n] [--scale f] [--region x,y,w,h] [--space shot|screen]`: one frame as PNG, scaled down to `--max` pixels on its long side (1568 by default). `--region` is read in the same space as a click.
- `twin click <name> <x> <y> [--button left|right|middle] [--double] [--glide ms] [--space shot|screen]`: moves the pointer and clicks. With `--glide` the pointer travels to the point in that time instead of jumping, as in a recording of a person at work.
- `twin move <name> <x> <y> [--glide ms] [--space shot|screen]`: moves the pointer without pressing. A glide starts where `twin` last left the pointer and is eased at both ends.
- `twin type <name> <text> [--cps n]`: types text, Unicode included; a character that needs Shift is sent with Shift held. `--cps` types at about that many characters a second (1 to 100), with a person's uneven rhythm; without it the text goes in at once.
- `twin key <name> <combo>`: a key or a chord, such as `return`, `escape`, `cmd+t`, `cmd+shift+4`, `ctrl+c`.
- `twin scroll <name> <x> <y> <dy> [--dx n] [--space shot|screen]`: scrolls at the point.
- `twin drag <name> <x1> <y1> <x2> <y2> [--glide ms] [--space shot|screen]`: presses, moves, releases. `--glide` is the time to the start, and again to the end with the button held.
- `twin wait <name> [--idle ms] [--timeout ms]`: returns once the screen has been still for `--idle` ms. A blinking caret does not count as change.
- `twin do <name> <steps.json|->`: runs a list of steps in one screen session, from a file or from standard input.

### A list of steps

`twin do` keeps an even pace, with no start of a program between one act and the next: for a
script, or for a run worth recording.

```json
[
  { "pause": 1500 },
  { "click": [640, 420], "glide": 900 },
  { "type": "Hello from a twin", "cps": 14 },
  { "key": "return" },
  { "wait": { "idle": 600, "timeout": 5000 } },
  { "screenshot": { "o": "after.png" } }
]
```

| Step | What it takes |
| --- | --- |
| `"move": [x, y]` | `glide` |
| `"click": [x, y]` | `button`, `double`, `glide` |
| `"drag": [x1, y1, x2, y2]` | `glide` |
| `"scroll": [x, y, dy]` | `dx` |
| `"type": "text"` | `cps` |
| `"key": "combo"` | |
| `"wait": {}` | `idle` and `timeout`, inside it |
| `"pause": ms` | |
| `"screenshot": {}` | `max` and `o`, inside it |

A step with a point may also carry `space`. The whole list is read before the first step runs:
a step with no action from this table, with two, or with an option its action does not take is
refused, and nothing is done to the twin. A key name `twin` does not know, or a `cps` outside 1 to
100, is found only when its step comes, after the steps before it ran. A step that fails stops the
list, and the error names it and what was done before it.

## Recording

- `twin record start <name> --to <dir> [--fps n] [--cursor|--no-cursor] [--clicks] [--codec h264|hevc] [--camera] [--zoom z] [--aspect source|16:9|9:16|1:1]`: records the screen into a new MP4 in `dir` on this Mac, at most `--fps` frames a second (60 unless told). The file grows as it records and plays even if cut off. `--camera` also makes the film of `twin record camera` when it ends; `--zoom` and `--aspect` are that film's, and ask for it too. A macOS twin records inside the guest at full Retina size, the cursor drawn and, with `--clicks`, a ring where a button goes down. Linux, Android, iPhone and Windows twins are recorded on this Mac from their screen, at its size, with no cursor or rings.
- `twin record stop <name>`, `twin record status <name>`: ends it once the file is whole; how far it is. `twin down` and `twin rm` end a running recording the same way first and name the file; one that is not whole in 60 s (5 s with `--force`) is left to finish by itself.
- `twin record camera <video> [--preset short|demo|square|screen] [--zoom z] [--aspect source|16:9|9:16|1:1] [--from ms] [--to ms] [--out file] [--keep-pauses] [--codec h264|hevc]`: films a recording again through a live camera that comes in where things were clicked and typed, from the acts kept beside the video. Works the same for every system. A preset is a shape and a zoom (`short` 9:16 at 2.2, `demo` 16:9 at 1.8, `square` 1:1 at 2, `screen` the screen's own shape at 1.8), and `--zoom` (1 to 4) and `--aspect` override it. `--from` and `--to` film a part. Stretches where nothing happens are cut short unless `--keep-pauses`. The film goes to `<video>-camera.mp4` beside the recording, or to `--out`; the recording does not change.
- `twin record sheet <video> [--count n] [--width px] [--out file]`: frames of a video in one PNG, to check a take: 12 of them, each 320 pixels wide, unless told.

## Commands in the twin

These go to the agent in the guest, over a virtual socket of the machine: no network, no
terminal window.

- `twin sh <name> [--cwd dir] [--env K=V,…] [--sudo] [--timeout ms] -- <command>`: runs the command in the guest's login shell, as your shell would: output as it comes, the command's exit code, your standard input passed in. Ctrl+C stops it and everything it started.
- `twin exec <name> [--cwd dir] [--timeout ms] -- <program> <args…>`: runs one program with its arguments, no shell.
- `twin put <name> <local> <remote>`, `twin get <name> <remote> <local>`: copies a file in or out, byte for byte. A directory goes whole, with its modes and symbolic links, so an app's code signature still holds; extended attributes such as quarantine stay behind.
- `twin permissions <name>`: what the guest's agent may do on its own screen (Accessibility, Screen Recording, Automation of System Events and Finder), read without a prompt. For a twin of this Mac it also says whether captures in the guest go without macOS's "bypass the system private window picker" question; when not, `twin down` and `twin up` approve them.

Measured on a twin of `tahoe`: `twin sh work -- true` takes 6.6 ms, `twin exec` 4.2 ms,
`twin sh --sudo` 12.9 ms, and 5 MB through standard input and back 40 ms.

## Style

A profile is JSON: `appearance` (`dark` or `light`), `accent`, `wallpaper` (a colour or an
image), `dock` (`autohide`, `size`), `desktopIcons`, `menuBarClock`, `resolution`, `packages`,
`files` to copy in, and `run`, programs to run last.

- `twin style plan <profile.json> [--os macos|linux]`: the steps the profile becomes, changing nothing. Each step is a program with its arguments, never a shell string.
- `twin style apply <name> <profile.json>`: runs those steps in the twin, in order, and stops at the first that fails, naming it.

## The rest

- `twin mcp`: the MCP server on standard input and output. See [Agents](agents.md).
- `twin guest serve --listen <url>`: the agent inside a twin: `vsock:7000`, `tcp://host:port` or `unix:path`.
- `twin guest display [--set WxH] [--dry-run]`: inside a macOS guest, the display's mode and every mode it offers, in points and pixels with the scale; `--set` picks the mode of those points, a Retina one first.
- `twin bench [--json]`: the release build's own figures.
- `twin version`: the name and version.
