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
   (dark mode, the lab's wallpaper, no widgets, no key repeat, SSH on, no banners, no automatic
   updates) and `lean.sh` (Siri, Spotlight indexing, widgets, Home, calls, photo
   and media analysis, suggestions, Apple Intelligence and Time Machine off).
5. It stops the machine, clears the "Software Update Available" notice the tools' install
   leaves, with the badge it puts on System Settings, and locks the follow-up store: macOS scans
   for updates two minutes after every boot whatever its settings say, and no twin's scan can
   badge System Settings again.
6. It starts the machine once more and stops it only once the desktop is drawn, so a clone's
   first boot shows its desktop as soon as its agent answers. If a step fails, nothing is left
   but the install, kept to prepare again.

The display is 3024x1964 at 254 ppi, a 14-inch laptop's Retina screen, which the agent shows as
1512x982 points at twice the pixels; the memory is 4096 MiB. The scripts are in the repository,
in `images/macos/`, and carried inside `twin`.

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

## Sizes

An image keeps the processors and memory it was installed with; `twin create` and
`twin image make` take `--cpus` and `--memory` to change them for that clone. A running twin holds
its memory plus about 1.5 GB on the host and keeps it until it stops, so the default for a new
image is 4 GB.

| Guest | Ready for commands | Held on the host |
| --- | --- | --- |
| 8 GB, 4 processors | 18.1 s | 7.6 GB |
| 4 GB, 4 processors | 16.7 s | 5.6 GB |
| 8 GB, 6 processors | 14.7 s | 8.4 GB |

## Sharing images

macOS's license does not let us hand out copies of macOS, and Xcode's command line tools may not
be passed on either. So twin does not download ready images from us: every image is installed
from Apple on the Mac it runs on.
