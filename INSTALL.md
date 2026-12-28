# Installing localix-twin, for an agent

You are setting up `twin` on a person's Mac so that you can drive a separate computer: see its
screen, click, type and run commands in it, without touching theirs. Follow the steps in order,
run each check, and stop at the first one that fails: say what it printed.

## 1. Check the Mac

```sh
uname -s; sysctl -n hw.optional.arm64; sw_vers -productVersion
```

Needed: `Darwin`, `1` (Apple silicon) and macOS 15 or newer. Otherwise stop: twin does not run here.

## 2. Install the binary

```sh
curl -fsSL https://raw.githubusercontent.com/localixai/localix-twin/main/install.sh | sh
```

It checks the signed release against its SHA-256 and writes to `~/.local/bin`. It needs no `sudo`.
Check it with `~/.local/bin/twin version`. If `twin` is not found by name, tell the person to add
`~/.local/bin` to their `PATH`; do not edit their shell profile unasked.

## 3. Connect yourself

Claude Code:

```sh
claude plugin marketplace add localixai/localix-twin
claude plugin install localix-twin@localix-twin
```

Any other MCP client: add this server to its configuration, with the full path from step 2, since
an app started from the Dock may not have `~/.local/bin` on its `PATH`.

```json
{ "mcpServers": { "twin": { "command": "/Users/NAME/.local/bin/twin", "args": ["mcp"] } } }
```

The tools appear in the client's next session. Until then the `twin` command does the same work.

## 4. Prove it works

```sh
twin create box --os linux
twin up box --wait
twin screenshot box
```

The first run downloads Ubuntu's cloud image, about 230 MB. Open the PNG whose path the last
command prints and look at it: you should see a Linux desktop. Then remove what you made:

```sh
twin down box && twin rm box
```

## 5. Ask before the large one

A clean **Mac** needs one image, made once: about 40 GB free and about 30 minutes. Ask the person
before you run it.

```sh
twin image install tahoe
twin create work --from tahoe && twin up work --wait
```

An **Android** phone needs about 2.4 GB from Google once, and 8 GB free while it is unpacked. It
comes under Google's terms, which are the person's to accept: run `twin setup android`, show them
the addresses it prints, and only once they agree run

```sh
twin setup android --accept-licenses
twin create pixel --os android && twin up pixel --wait
```

An **iPhone** needs Xcode. `twin setup ios` says what is missing and waits for the person: Xcode
from the App Store, then its license, which an administrator accepts. It then downloads iOS,
about 8 GB, and `twin create iphone --os ios` works. `twin setup <os> --check` only looks.

## Rules

- Remove only the twins you created. `twin list` shows the others: leave them alone.
- Put no real account, password or key into a twin: its user and password are both `twin`.
- Apple allows two macOS twins at a time on one Mac.

If twins stop working after an update, `twin doctor` says what is wrong and `twin doctor --fix <id>`
mends it.

Every command: `twin help`, or [the docs](https://twin.localix.ai/docs/commands).
