# Security

## Reporting a vulnerability

Please report it privately through
[GitHub's security advisories](https://github.com/localixai/localix-twin/security/advisories/new),
never in a public issue. Say what an attacker can do and how to reproduce it. You will get an
answer within a week; a fix goes out as a patch release with credit to you, unless you prefer
otherwise.

Only the latest release is supported.

## What localix-twin can reach

`twin` runs as you. A twin is a machine you point it at, or a virtual machine it makes for you; the
facts below are from [`docs/CONTRACT.md`](docs/CONTRACT.md) and [`AGENTS.md`](AGENTS.md).

- **Its own files.** The home is `$TWIN_HOME`, else `~/.localix-twin`. A twin's record
  (`twin.json`) sits there, and for an `attach` twin it holds the screen's address as given, which
  can carry the VNC password (`vnc://:secret@host:port`). Records are written to a temporary file
  and renamed into place (T4). `twin` makes the home for your account alone and records only you can
  read (T2); a `$TWIN_HOME` that was there keeps the mode you gave it.
- **The twin.** `twin` reaches a machine through its screen (VNC) and its agent (`twin guest serve`).
  It sees what the screen shows and types and clicks on it. Through the agent it runs programs,
  with timeouts, and puts and gets files, as the agent's user in the guest. For a `vz` twin the
  agent listens on vsock in the guest; for an `attach` twin it is whatever address you gave.
- **Virtual machines.** The `vz` engine uses Apple's Virtualization framework and needs the
  virtualization entitlement, so `twin` is signed (`scripts/sign`). Its screen is the framework's
  VNC server on a free local port with a new password for each run, and the machine's network is
  a card behind NAT. Shared folders reach the guest only when `twin up --share` names them,
  and this Mac's clipboard never does.
- **Style steps.** A style plan is a list of programs and their arguments or file puts, never a
  shell string built from profile text (T28); `twin style plan` shows them before they run.
- **The guest.** The images `twin` documents use the user `twin` with the password `twin` and sudo
  without a password. A twin is a machine to throw away, not to keep secrets in. A macOS image's SSH
  takes keys alone; one made by `twin` 0.2.3 or older takes the password until it is made again.
- **Network.** `image install` downloads Apple's restore image once and resumes it when cut. The
  first `create --os linux` (or `image install --os linux`) downloads Ubuntu's cloud image from
  `cloud-images.ubuntu.com` and checks it against a SHA-256 carried in `twin`. Making an image
  ready also fetches programs inside the guest: on macOS Xcode's command line tools from Apple,
  then Homebrew's installer from GitHub and the packages it installs; on Linux the desktop's
  packages from Ubuntu. A style profile's `packages` come from Homebrew or Ubuntu too. No ready
  images are downloaded from the lab.
- **The plugin.** It starts `twin mcp` and carries skills; it holds no logic of its own, so what it
  can reach is what `twin` can, every file of yours included. `twin_get`, `twin_do` and the
  recording tools write on this Mac at the path the agent names; `twin_put` and `twin_style` copy
  the files it names into the twin. A page the agent reads in a twin can ask for either, so allow
  these tools one call at a time. Each tool's `annotations` say whether it only reads, but they are
  hints to the client and stop nothing.
- **Unsafe code.** `unsafe` exists only in `crates/vz`, each block with a `// SAFETY:` comment (S19).
