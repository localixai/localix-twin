# Agents

An agent drives a twin through `twin mcp`, which gives it the commands as tools. The Claude Code plugin in the repository is the first client: it starts the server and adds three skills.

## The MCP server

`twin mcp` speaks MCP on standard input and output. It has a tool for each command an agent needs:
`twin_list`, `twin_show`, `twin_images`, `twin_create`, `twin_up`, `twin_down`, `twin_rm`,
`twin_attach`, `twin_screenshot`, `twin_click`, `twin_move`, `twin_type`, `twin_key`,
`twin_scroll`, `twin_drag`, `twin_wait`, `twin_do`, `twin_exec`, `twin_put`, `twin_get`,
`twin_style`, `twin_permissions`, and `twin_record_start`, `twin_record_stop`,
`twin_record_status`, `twin_record_camera`, `twin_record_sheet`. Their arguments are the flags
an agent needs. Images are made in a terminal, and `twin_exec` runs a command line when its
`argv` names the shell: `["zsh", "-lc", "cd app && npm test"]`, with `bash` on Linux and
`["sh", "-c", "ls /sdcard"]` on Android. Of an output over 32 KiB a stream it gives the two ends
and says how to read the rest.

`twin_list` and `twin_show` tell the agent what runs: each twin's state (`running, ready`,
`running, booting`, `stopped`), image, processors, memory, disk, IP address, process and uptime,
so it can pick a twin, start one, or stop and remove what it made.

`twin_screenshot` returns the picture itself, so the model sees it at once, and its size, so a
click lands where the model saw the thing. `twin_up` takes `wait` to return once the twin answers
commands.

Any client that runs an MCP server over standard input can use it:

```json
{ "mcpServers": { "twin": { "command": "twin", "args": ["mcp"] } } }
```

## Android and iPhone

`twin_create` with `os: "android"` copies the person's Android Studio device or the phone
`twin setup android` brought, and with `os: "ios"` makes a device of Xcode's iOS Simulator. Every screen tool works on them: a click is a
tap, a drag a swipe, and `twin_key` takes `gohome` and `power` (Android also `back`). An Android
twin runs `twin_exec`, `twin_put` and `twin_get` in the device; an iPhone twin runs no agent.
See [Android](android.md) and [iPhone](ios.md).

## Windows

An agent drives Windows by its screen: `twin_attach` to the VM's VNC server, then every screen
tool works as on any twin, and the agent can walk Windows Setup itself once the person has
started the machine. No twin agent runs in Windows, so `twin_exec`, `twin_put`, `twin_get` and
`twin_style` do not reach it; commands go over Windows' own SSH server. The plugin's
drive-a-twin skill tells the agent all of this. Setting the machine up: [Windows](windows.md).

## The Claude Code plugin

```sh
claude plugin marketplace add localixai/localix-twin
claude plugin install localix-twin@localix-twin
```

The plugin is a client and holds no logic. Its launcher finds `twin` in `$TWIN_BIN`, then on the
`PATH`, then at `~/.local/bin/twin`, where `install.sh` puts it, then in the repository's
`target/release`. It brings three skills:

- **drive-a-twin**: look first, act in the screenshot's pixels, wait for the screen to settle,
  look again; open apps with `open -a` through the shell rather than by search; commands go
  through `twin_exec`, not typed into a terminal on the screen.
- **style-a-twin**: show the plan, check it with the person, then apply it.
- **record-a-demo**: set the scene, record one even take with `twin_do`, then cut it into a
  short, a 16:9 demo or a square clip with the live camera.

The same plugin is an Agent Plugins core package (`plugin/plugin.json`, `plugin/mcp.json`), so
other hosts that load that format can take it.

## In a real session

The plugin was run in Claude Code on a twin: take a screenshot, open TextEdit, type a line, check
it, read the macOS version. Opus finished in 24 turns and 34 s, Sonnet in 28 turns and 35 s.
