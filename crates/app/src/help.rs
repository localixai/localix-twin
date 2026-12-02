//! `twin help` (T39): what a person sees with no command, `help`, `--help` or `-h`. The commands
//! by what they work on, where to read more, and how to support the project.

/// The help text, printed as it is.
pub(crate) const TEXT: &str = "\
twin: a second computer for your agent, or for you (localix-twin)

Twins
  twin create <name> --from <image> [--cpus n] [--memory MiB]
  twin up <name> [--wait] [--timeout ms] [--share name=path[:ro],...]
  twin down <name> [--force]
  twin list | show <name> | rm <name>
  twin attach <name> --screen <vnc-url> [--agent <url>] [--os macos|linux]

Images
  twin image install <name> [--ipsw file] [--disk GiB] [--cpus n] [--memory MiB] [--keep-ipsw]
  twin image make <name> --from <twin|image> [--cpus n] [--memory MiB]
  twin image list | rm <name>

Screen
  twin screenshot <name> [-o file] [--max n] [--scale f] [--region x,y,w,h]
  twin click <name> <x> <y> [--button left|right|middle] [--double] [--space shot|screen]
  twin type <name> <text>     twin key <name> <combo>
  twin scroll <name> <x> <y> <dy> [--dx n]     twin drag <name> <x1> <y1> <x2> <y2>
  twin wait <name> [--idle ms] [--timeout ms]

Commands in the twin
  twin sh <name> [--cwd dir] [--env K=V,...] [--sudo] [--timeout ms] -- <command>
  twin exec <name> [--cwd dir] [--timeout ms] -- <program> <args...>
  twin put <name> <local> <remote>     twin get <name> <remote> <local>

Style, agents, the rest
  twin style plan <profile.json> [--os macos|linux]     twin style apply <name> <profile.json>
  twin mcp     twin guest serve --listen <url>     twin bench     twin version

Every command takes --json. Docs: https://twin.localix.ai/docs
Source: https://github.com/localixai/localix-twin

twin is free and made by a small lab without investors. If it saves you time, you can buy us a
coffee: https://buymeacoffee.com/localix
";

/// Whether the command line asks for help rather than a command.
pub(crate) fn wanted(argv: &[String]) -> bool {
    match argv.first().map(String::as_str) {
        None | Some("help" | "--help" | "-h") => true,
        Some(_) => false,
    }
}

#[cfg(test)]
#[path = "help_tests.rs"]
mod tests;
