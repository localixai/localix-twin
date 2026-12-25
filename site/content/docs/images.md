# Images

An image is a macOS installed from Apple's restore image and made ready; a twin is a copy-on-write clone of it. This page is how the image is made, and what is in it.

## The one image

```sh
twin image install tahoe                  # macOS from Apple, made ready with nobody at the screen
twin create work --from tahoe             # every twin starts from it
```

`twin image install` downloads macOS from Apple, installs it, and makes it ready with nobody at
the screen, in one command (about 8 minutes after the download):

1. While the install is stopped it writes onto its disk the agent (this `twin`, signed as
   `ai.localix.twin`), `seed.sh`, `lean.sh` and a step that runs `seed.sh` once as root at the
   first boot. Setup Assistant is marked done.
2. It starts the machine. `seed.sh` makes the user `twin` with the password `twin`, sudo without a
   password and automatic login, puts the agent in place to start at login, turns off sleep and
   automatic updates, and restarts into the user's session.
3. It stops the machine and writes the agent's privacy grants: Accessibility, Screen Recording,
   and Automation of System Events and Finder. A grant names the agent by its signing identifier,
   so a newer `twin` signed the same way keeps them.
4. It starts the machine and runs, through the agent, `dev.sh` (Xcode's command line tools,
   Homebrew, git, Node with npm and pnpm, Bun, Python with uv, jq, ripgrep, fd, gh), `golden.sh`
   (dark mode, the lab's wallpaper, no widgets, no key repeat, SSH on for keys alone, no banners,
   no automatic updates) and `lean.sh` (Siri, Spotlight indexing, widgets, Home, calls, photo
   and media analysis, suggestions, Apple Intelligence and Time Machine off).
5. It stops the machine, clears the "Software Update Available" notice the tools' install
   leaves, with the badge it puts on System Settings, and locks the follow-up store: macOS scans
   for updates two minutes after every boot whatever its settings say, and no twin's scan can
   badge System Settings again.
6. It starts the machine once more and stops it only once the desktop is drawn, so a clone's
   first boot shows its desktop as soon as its agent answers. If a step up to here fails, nothing
   is left but the install, kept to prepare again.
7. It boots the machine a last time, lets it settle and saves it as it runs, beside the disk. This
   is the quick start: a new twin resumes that machine instead of booting. If this step fails, the
   image is whole and its twins boot.

SSH takes no password, as every image has the same one. For your own `ssh` into a twin, add your
key through `twin` first:

```sh
twin sh work -- 'mkdir -p -m 700 ~/.ssh && cat >> ~/.ssh/authorized_keys' < ~/.ssh/id_ed25519.pub
```

An image made by an older `twin`, and the twins made from it, still take the password; make the
image again to close it.

The display is 3024x1964 at 254 ppi, a 14-inch laptop's Retina screen, which the agent shows as
1512x982 points at twice the pixels; the memory is 4096 MiB. The scripts are in the repository,
in `images/macos/`, and carried inside `twin`.

### The quick start

The first `twin up` of a new macOS twin takes about 4 s, because it resumes the saved machine. It
boots instead, in the times under [Sizes](#sizes), when:

- the twin was made from another twin, or from an image that has no quick start: one saved with
  `twin image make`, or made before twin had it;
- the twin was made with another `--cpus`, `--memory` or `--display` than the image's;
- `twin up` was given `--share` or `--fresh`;
- another twin that started this way from the same image is still running;
- the Mac's screen is locked.

Every later start is a boot too, unless the twin was stopped with `twin down --suspend`. An image
that has no quick start gets it from `twin image warm <name>`.

After an update of `twin` that brings a newer agent, the first `twin up --wait` of each new twin
also replaces the image's older agent, which takes longer. Run `twin image warm <name>` once, and
the saved machine has the new agent.

### A service back on

A twin that needs something `lean.sh` turned off gets it back with a style profile, not a second
image:

```json
{ "services": ["spotlight"] }
```

The names are `spotlight`, `siri`, `photos`, `widgets`, `suggestions`, `home`, `calls`,
`intelligence` and `timeMachine`. Indexing comes back at once, the rest from the next login.

### Bare macOS

`twin image install tahoe --bare` keeps macOS as Apple installs it, at Setup Assistant.
`twin image prepare <name> --from <bare>` makes the ready image from it and leaves it unchanged,
so the 18 GB download is needed once. An image made by hand through Setup Assistant takes the
same scripts through the agent, and `images/macos/permissions.sh` asks for each privacy
permission on its screen. A script goes in as a file, not through standard input: a program in it
that reads its own input, such as `brew install`, would read the rest of the script.

## Linux

```sh
twin image install ubuntu --os linux      # Ubuntu 24.04 with Xfce, about 45 s
twin create box --os linux                # the newest Linux image; makes ubuntu the first time
```

The Linux image is Ubuntu 24.04's minimal cloud image, pinned and checked against its SHA-256 (a
230 MB download), written as a sparse disk and set up at its first boot with nobody at the screen:
the user `twin` logged in to an Xfce desktop, twin's agent on the virtual socket, the lab's dark
wallpaper, and no screen blanking, notifications, updates or boot waits. With `twin up
<name> --wait` a twin of it shows its desktop in about 4 seconds, and `twin style apply` sets its
theme, wallpaper, desktop icons, resolution and apt packages. Linux guests are not counted against
Apple's two macOS guests.

A Linux image and its twins keep the agent they were made with. To get the agent of a newer `twin`,
remove the image with `twin image rm ubuntu`; the next `twin create --os linux` makes it again. Twins
you already have stay as they are.

## Sizes

An image keeps the processors and memory it was installed with; `twin create` and
`twin image make` take `--cpus` and `--memory` to change them for that clone. A running twin holds
its memory plus about 1.5 GB on the host and keeps it until it stops, so the default for a new
image is 4 GB. The times are of a macOS twin that boots, not of the [quick start](#the-quick-start).

| Guest | Cold boot, to ready for commands | Held on the host |
| --- | --- | --- |
| 8 GB, 4 processors | 18.1 s | 7.6 GB |
| 4 GB, 4 processors | 16.7 s | 5.6 GB |
| 8 GB, 6 processors | 14.7 s | 8.4 GB |

## Sharing images

macOS's license does not let us hand out copies of macOS, and Xcode's command line tools may not
be passed on either. So twin does not download ready images from us: every image is installed
from Apple on the Mac it runs on.
