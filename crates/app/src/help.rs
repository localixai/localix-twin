//! `twin help` (T39): what a person sees with no command, `help`, or `--help` or `-h` anywhere
//! before `--`. The commands by what they work on, where to read more, and how to support the
//! project.

/// The help text, printed as it is.
pub(crate) const TEXT: &str = "\
twin: a second computer for your agent, or for you (localix-twin)

Start here (once, about 30 minutes: macOS from Apple, made ready with nobody at the screen)
  twin image install tahoe
  twin create work --from tahoe && twin up work --wait && twin screenshot work

What a system needs
  twin setup linux|android|ios [--check] [--accept-licenses]
                            brings it, step by step, and mends it; Android needs no Android Studio
  twin doctor [--fix <id> [--accept-licenses]]
                            what an update or a deleted file left wrong; --fix mends one

Twins
  twin create <name> --from <image|twin> [--cpus n] [--memory MiB] [--display WxH[@ppi]]
  twin create <name> --os macos|linux|android|ios [--from ...]  android: AVD, ios: device type
  twin up <name> [--wait] [--timeout ms] [--fresh] [--share name=path[:ro],...]
  twin down <name> [--suspend|--force]
  twin open <name>          its screen in a window here, for your own mouse and keyboard
  twin view <name>          its screen live on stdout as H.264, input on stdin, for programs
  twin list | show <name> | rm <name>
  twin attach <name> --screen <vnc-url> [--agent <url>] [--os macos|linux]

Images
  twin image install <name> [--bare] [--ipsw file] [--disk GiB] [--cpus n] [--memory MiB]
                     [--display WxH[@ppi]] [--keep-ipsw] [--timeout ms]
                     macOS, made ready (user twin, agent, tools) unless --bare
  twin image install <name> --os linux [...]     Ubuntu, the same flags but the ipsw ones
  twin image prepare <name> --from <bare image> [--memory MiB] [--display WxH[@ppi]]
                     [--timeout ms]
  twin image make <name> --from <twin|image> [--cpus n] [--memory MiB] [--display WxH[@ppi]]
  twin image warm <name> [--timeout ms]    macOS: its new twins start in about 4 s, not booting
  twin image list | rm <name>
  twin prune [--yes]        what interrupted installs left on the disk; --yes removes it

Screen (points and regions are in the last full screenshot's pixels)
  twin screenshot <name> [-o file] [--max n] [--scale f] [--region x,y,w,h] [--space shot|screen]
  twin click <name> <x> <y> [--button left|right|middle] [--double] [--glide ms]
             [--space shot|screen]
  twin move <name> <x> <y> [--glide ms] [--space ...]     glide: eased, from where it was
  twin type <name> <text> [--cps n]     twin key <name> <combo>
  twin scroll <name> <x> <y> <dy> [--dx n] [--space ...]
  twin drag <name> <x1> <y1> <x2> <y2> [--glide ms] [--space ...]
  twin wait <name> [--idle ms] [--timeout ms]
  twin do <name> <steps.json|->     many steps in one session (move, click, type, wait, shots)
  twin record start <name> --to <dir> [--fps n] [--cursor|--no-cursor] [--clicks]
                    [--codec h264|hevc] [--camera] [--zoom z] [--aspect source|16:9|9:16|1:1]
  twin record stop <name>          twin record status <name>
  twin record camera <video> [--preset short|demo|square|screen] [--zoom z] [--aspect a]
                     [--from ms] [--to ms] [--out file] [--keep-pauses] [--codec h264|hevc]
                     the live camera's film
  twin record sheet <video> [--count n] [--width px] [--out file]   frames of a video in one PNG

Commands in the twin
  twin sh <name> [--cwd dir] [--env K=V,...] [--sudo] [--timeout ms] -- <command>
  twin exec <name> [--cwd dir] [--timeout ms] -- <program> <args...>
  twin put <name> <local> <remote>     twin get <name> <remote> <local>   (files or directories)
  twin permissions <name>     what the agent may do on the twin's screen

Style, agents, the rest
  twin style plan <profile.json> [--os macos|linux]     twin style apply <name> <profile.json>
  twin mcp     twin guest serve --listen <url>     twin guest display [--set WxH] [--dry-run]
  twin bench     twin version

Every command takes --json. Docs: https://twin.localix.ai/docs
Source: https://github.com/localixai/localix-twin

twin is free and made by a small lab without investors. If it saves you time, you can buy us a
coffee: https://buymeacoffee.com/localix
";

/// Whether the command line asks for help rather than a command; after `--` it is the program's.
pub(crate) fn wanted(argv: &[String]) -> bool {
    match argv.first().map(String::as_str) {
        None | Some("help" | "--help" | "-h") => true,
        Some(_) => argv
            .iter()
            .take_while(|a| *a != "--")
            .any(|a| a == "--help" || a == "-h"),
    }
}

#[cfg(test)]
#[path = "help_tests.rs"]
mod tests;
