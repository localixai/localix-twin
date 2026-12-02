# Changelog

## 0.1.0 — unreleased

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
