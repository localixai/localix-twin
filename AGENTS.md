# AGENTS.md — localix-twin

The guide for any agent working in this repository. localix-twin gives an agent, or a person, a
twin of a computer: a machine it can see, click, type into, run commands in and style, then throw
away. The product is the engine and its one binary, `twin`: a command line, an MCP server, the
guest agent, and `vz`, its own engine on Apple's Virtualization framework (install macOS from
Apple's restore image, clone, start, stop). The plugin in `plugin/` is its first client, for Claude
Code and for clients of the Agent Plugins core (a dual package, Agent Plugins Extended §18.3); it
holds no logic of its own. It follows the Localix Lab engineering standard (`LS-` ids) from its first commit.

**`docs/CONTRACT.md` is binding.** Every observable behaviour has an id (`T<n>`); the acceptance
exam in `tests/acceptance/` is written against it. Where the code and the contract disagree, the
code is wrong; a change of behaviour changes the contract first.

## Layout

| Path | What it is |
| --- | --- |
| `crates/core` (`twin-core`) | The rules, no I/O: records and names, endpoints, the RFB protocol as a streaming state machine (`rfb_wire`, `rfb_reader`), keys and pointer input, the frame and its area-averaged rendering, style profiles and plans with one strategy per guest OS (`style_macos`, `style_linux`, picked in `styling`), the agent's protocol, its screen permissions (`access`), display modes and the HiDPI pick (`display`), protobuf and gRPC frames (`proto`), the emulator's messages and input (`emulator_wire`), the RFB server side (`rfb_server`), changed tiles and a drawn screen (`screen_diff`), an iPhone's touches and keyboard (`sim_input`) and its runtime and device type (`sim_catalog`), what `image prepare` writes onto a stopped disk (`prepare`), whether a screen shows its desktop (`desktop`), a live screen (T68): its messages (`view_wire`), which picture is made and when (`view_flow`), a browser's keys (`view_keys`), the wheel's finger (`view_touch`) and a viewer's input on each kind of guest (`view_ios`, `view_android`, `view_desktop`), the two ends of a long output (`excerpt`), what an OS needs on this Mac and how it stands (`setup`, T69), Google's Android packages twin pins (`android_packages`) and what is wrong with the twins (`doctor`, T70) |
| `crates/vz` (`twin-vz`) | The edge of the OS, the one crate with `unsafe`: Apple's Virtualization framework behind a safe interface (`config`, `machine`, `machine_screen` its frames as they come, `install`, `vnc`, `mainloop`), vsock sockets, what a process may do on its screen (`access`), the guest's display modes (`display`), whether this Mac's screen is locked (`session`), an iOS Simulator device's display and input through Xcode's private SimulatorKit (`sim`, `sim_hid`, `sim_screen` its display, `sim_turn` turning it), the live screen's encoder (`live`) and the pictures it takes (`picture`), a macOS guest's recorder (`record`) and the host's encoder of a screen's frames (`record_host`); a stub elsewhere than macOS (`stub`, `stub_live`) |
| `crates/adapters` (`twin-adapters`) | What the core decides, performed: the store (`store`), screen sessions with a reader thread holding the live frame (`screen`, `screen_reader`, `screen_follow` the next frame for a recorder, `screen_input` spaced keys and waiting for the app), the agent server (`agent_server`) and client (`agent_client`, `agent_link` its connection, given up at one moment), programs with timeouts (`program`, `program_output` what of their output is their own), engines as strategies (`engine`: `attach`, `vz`, `emulator`, `simulator`), the `emulator` engine for Android (`android_sdk`, `emulator_boot`, `emulator_runner`, `emulator_left` an emulator whose runner died, `android_golden` the first start's dark mode and staying awake, `grpc_curl`, `twins_android`), the `simulator` engine for iPhone (`simulator_set` Xcode's `simctl` on the twin's own device set, `simulator_runner`, `simulator_engine`, `phone_control` the control socket of either phone's runner, `twins_ios`), `screen_bridge` serving either one's screen and input as VNC on loopback from the newest picture (`screen_latest`), the live screen of a running twin (`view_server` its socket, `viewer` one viewer's threads, `view_device` what a device gives them, `simulator_view`, `emulator_view` with `emulator_hands`, `vz_view` and `vz_view_screen` for a macOS that hands no display over), VM bundles on disk (`vm_store`), who runs a machine told by locks (`run_lock`, for every engine), who makes an image and what a cut making left (`image_making`, `image_bare` the bare image on the way to a ready one, `restore_cache` Apple's restore images, `vm_disk_left` a disk still attached, `leftovers` what `prune` finds of them, T66), the `vz` runner (`vz_runner`, `vz_loop` what it does while the machine runs, `vz_unrestored` a saved state that would not restore), a macOS image's warm start (`vz_warm`, `twins_warm`, and `vz_time` its clock as it wakes, T65), its control socket (`vz_control`) and the guest's readiness (`vz_ready`), PNG, the operations both front ends call (`twins`, `twins_agent`, `twins_tree` for directories, `twins_vz`, `twins_open` the screen in a window for a person (T67), `twins_view` its live stream for a program (T68), `twins_install`, `twins_prepare` for `image prepare`, `twins_record` and `twins_record_host` for recording inside a macOS guest or on this Mac, `twins_record_pump` the process that writes the file, `access`, `guest_display`), a stopped disk's Data volume opened on the host (`vm_disk`), what an OS needs brought step by step (`setup`, a strategy each: `setup_linux`, `setup_android` with `android_own` twin's own SDK, `setup_ios` with `xcode`; `download` a pinned file resumed when cut, `folder_watch` waiting for what a person does, `hang_up` a reader that left; T69), `doctor` with `run_version` who runs a machine (T70), the bench |
| `crates/app` (`twin`) | The binary: the command grammar (`cli`), the commands (`commands`, `commands_vz`, `commands_image`, `commands_guest`, `commands_setup`), the help (`help`, which carries the cup), the MCP server (`mcp`, `mcp_tools`); the one place failures become exit codes |
| `tests/repo.rs` | The repository's rules as tests (`twin-rules`) |
| `tests/acceptance/` | The contract's exam: Node, no dependencies, run by `node scripts/score.mjs`; a case starts processes through `lib/proc.mjs` alone, so a run interrupted or past its time limit leaves none behind (`interrupt.test.mjs`) |
| `bench/budgets.json` | What `twin bench` holds the release build to (T37) |
| `.claude-plugin/marketplace.json` | The marketplace at the root: one entry, `./plugin` |
| `plugin/` | The plugin: its two forms (`.claude-plugin/plugin.json`, `plugin.json`, `.mcp.json`, `mcp.json`, kept equal), `scripts/twin-mcp` (starts `twin mcp`: `$TWIN_BIN`, `twin` on PATH, `~/.local/bin/twin`, then `target/release/twin`), `skills/` (driving a twin, styling one) |
| `images/macos/` | The steps of the one ready image, carried in `twin` and run by `image install` and `image prepare` (T43): `seed.sh` (as root at the first boot: the user, autologin, the agent, `lean.sh` kept in the guest), `golden.sh`, `lean.sh` (also `lean.sh on <group>`, a profile's `services`, T45), `dev.sh`, the wallpaper; `permissions.sh` asks for the agent's permissions on the screen of an image made otherwise (T41) |
| `images/android/` | An Android twin's first start (T60): `golden.sh` (dark and awake, each step best effort), carried in `twin` |
| `site/` | twin.localix.ai, from the lab's site template; its own `AGENTS.md` and `README.md` hold there |
| `twin.entitlements`, `scripts/sign` | The virtualization entitlement and the ad hoc signing a `twin` that runs VMs needs |
| `scripts/check` | The one entry point for the Rust checks; `scripts/setup` wires the hooks |
| `scripts/guest-linux` | The agent a Linux guest runs, built from this Mac for `aarch64-unknown-linux-musl` |

## Commands

- `scripts/check --fast`: fmt, clippy, the repository's rules; seconds.
- `scripts/check`: fast, then the unit tests.
- `node scripts/score.mjs`: builds the release binary once and runs the acceptance exam; ends with
  `score: <passed> / <total>`. One run at a time on a laptop.
- `twin bench --json`: the figures of `bench/budgets.json`.
- `claude plugin validate . --strict` and `claude plugin validate plugin --strict`: the
  marketplace and the plugin.
- `scripts/sign target/release/twin`: after a build, before running a VM. `node scripts/score.mjs`
  builds the release binary too, so sign again after it.

## Product rules

- **Engines and guest OSes are strategies.** Only `engine.rs` names engines and only `styling.rs`
  names OS strategies; a new engine or OS is a new strategy there, never an `if` elsewhere (T1).
- **The screen client always announces the cursor pseudo-encoding** (`rfb_wire::ENCODINGS`): the
  Virtualization framework's own VNC server stops the whole VM when a client does not (T33).
- **Modifier keys are a strategy of the screen** (`keys::Keymap`, picked by the desktop name in
  the server's init): Apple's Virtualization screen reads Alt_L as Command and Meta_L as Option;
  other screens follow X11 (Super is Command). Found on a macOS 15 guest; a new screen kind is a
  new keymap there.
- **Frames are asked for only when needed** (a screenshot, a wait): a command that only types or
  clicks leaves nothing unread, so it closes at once without a reset. Apple's screen never hangs
  up on a half-close, so a session that did ask for frames waits at most 150 ms for it.
- **A flicker is not change** (`flicker::Flicker`): an update whose rectangles all show a picture
  that rectangle showed in its last 16 updates does not reset the idle clock. A macOS caret fades
  through several pictures in one 64x64 tile; with every update counted, a focused text field
  kept `wait` from ever returning.
- **Waiting follows events.** Screen waits wake on the reader's updates (a condition variable),
  programs on their exit or deadline; nothing sleeps in a loop (LS-EVT-1).
- **A guest says when it is up.** Its agent, bound to vsock 7000, connects once to the host's
  vsock 7001 (`vz_ready::READY_PORT`); the runner's listener refuses the connection and marks the
  machine ready, and `up --wait` waits on that mark through the control socket. A twin is never
  asked again and again whether it has booted.
- **The ready image is saved settled** (T43): booted once more and stopped only once its desktop
  is drawn (`desktop::drawn`, the Dock's coloured icons, awaited on the screen's updates). An
  image stopped before that made every clone's first boot show the Apple logo and then a grey
  desktop for 25 to 40 s after its agent was up; a still screen is no signal, as both are still.
- **Style steps are argv or a put, never a shell string built from profile text** (T28).
- **One image, ours, from Apple's restore image** (`twin image install`): a need one twin has is a
  style profile's field, never a second image (T45). Images made for another
  tool may refuse to run outside it: a Cirrus Labs base image shuts itself down about 13 s after
  every boot unless the host has a console port named `tart-version-*`. We never imitate another
  tool to get past such a check; `image make --from <tart-vm>` stays for images that do not do it.
- **Clones keep the machine identifier** (the ECID the install was made for) and take a new MAC.
- **The machine lives on the main queue** and the runner serves the main run loop
  (`twin_vz::run_on_main`): the framework delivers display and delegate work there.
- **The plugin is a client.** It starts `twin mcp` and carries skills; whatever it needs is a
  command of `twin` first, never logic in the plugin.
- **The plugin's two forms stay equal**: the same name, version and description in both manifests
  and `Cargo.toml`, the same server in both MCP files. A version change touches all of them and
  `CHANGELOG.md`.
- English only. Commit only when asked; never push unasked.

## Rules

Each rule has a local id and the lab's. "Checked by" names what holds it; **review** means nothing
does yet, and a reviewer holds it.

| Id | Lab id | Rule | Checked by |
| --- | --- | --- | --- |
| S1 | LS-ARCH-1, LS-ARCH-2 | `core` and `vz` name no workspace crate; `adapters` names only those two; `app` names `core` and `adapters`; nothing names `app`. A new crate takes a row in `CRATES` first. | `tests/repo.rs` `ls_arch_2_crates_name_only_those_below` |
| S2 | LS-ARCH-2 | In the core, `id` < `command` < `store`: a module imports only those below it. | `tests/repo.rs` `ls_arch_2_core_modules_import_only_below` |
| S3 | LS-CORE-1, LS-CORE-3 | The core does no I/O and reads no clock. | `tests/repo.rs` `ls_core_1_the_core_does_no_io`; `clippy.toml` `disallowed-methods` |
| S4 | LS-CORE-5 | The core builds for `wasm32-unknown-unknown`. | `scripts/check --all` (`wasm`) |
| S5 | LS-CORE-6 | Ordered maps only, so the same commands give the same output. | `clippy.toml` `disallowed-types` |
| S6 | LS-ERR-1 | No panic in working code. | the clippy deny list in `Cargo.toml` |
| S7 | LS-ERR-2 | Every failure is a `Failure` with a contract `Code`; the app maps a code to the exit code in one place (`main.rs`). | **review** |
| S8 | LS-ERR-3, LS-ERR-6 | An error keeps its cause; no silent cast. | clippy `map_err_ignore`, `unused_result_ok`, `cast_*` |
| S9 | LS-TYPE-2 | Names and endpoints are types made only by their parsers (`TwinName`, `ScreenUrl`, `AgentUrl`). | **review** |
| S10 | LS-TYPE-3 | Own enums are matched without a `_` arm. | clippy `wildcard_enum_match_arm` |
| S11 | LS-EVID-3 | The core's parsers and maps hold for any input: an RFB stream split anywhere reads the same, shot pixels map back inside the screen. | `crates/core/tests/model.rs` (proptest) |
| S12 | LS-EVID-2, LS-REPO-3 | Unit tests sit beside their file as `x_tests.rs`, wired by `#[path]`. | `tests/repo.rs` `ls_repo_3_…` |
| S13 | LS-EVID-8 | No bare `#[ignore]`. | `tests/repo.rs` `ls_evid_8_…` |
| S14 | LS-PERF-1 | The budgets of `bench/budgets.json` hold. | `twin bench`, the acceptance exam (`bench.test.mjs`) |
| S15 | LS-REPO-1 | At most 300 lines of working code a file. | `tests/repo.rs` `ls_repo_1_files_are_small` |
| S16 | LS-REPO-2 | At most 100 lines a function, bounded complexity. | clippy `too_many_lines`, `cognitive_complexity` |
| S17 | LS-DOC-3, LS-DOC-7 | Every file opens with `//!` saying what it is; English only. | `tests/repo.rs` `ls_doc_3_…`, `ls_doc_7_…` |
| S18 | LS-RS-1, LS-GATE-5 | Every crate takes the workspace lints; an exception is `#[expect(…, reason)]`. | `tests/repo.rs` `ls_rs_1_…`; clippy `allow_attributes` |
| S19 | LS-SEC-3 | `unsafe` only in `crates/vz`, each block with a `// SAFETY:`; every other crate denies it. | `unsafe_code = "deny"` in the workspace, allowed by `crates/vz/src/lib.rs` alone; `clippy::undocumented_unsafe_blocks` |
| S20 | LS-DEP-2, LS-DEP-3, LS-DEP-4 | `Cargo.lock` is committed; `cargo deny` passes; the declared `rust-version` builds. | `deny.toml`; CI `check` and `msrv` jobs |
| S21 | LS-DEP-1 | Every dependency has its reason beside it in its manifest. | **review** |
| S22 | LS-GATE-1, LS-GATE-4 | The hooks and CI call `scripts/check`, nothing of their own. | `.github/workflows/ci.yml`, `scripts/hooks/` |

The whole standard: `standard/README.md` in the lab's workspace repository.
