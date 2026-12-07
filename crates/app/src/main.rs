//! `twin`: localix-twin's one binary (docs/CONTRACT.md §3). It reads the command line, runs the
//! command, and maps a failure to its exit code in one place (LS-ERR-2): usage 2, not found 3,
//! timeout 4, anything else 1. With `--json` stdout holds exactly one JSON value.
//!
//! Built for Windows it is a guest's agent alone (T64): `twin guest serve`, with no console of its
//! own, so the task that starts it at sign-in opens no window on the guest's desktop; every other
//! command is `unsupported` there.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod cli;
#[cfg(unix)]
mod commands;
mod commands_guest;
#[cfg(unix)]
mod commands_motion;
#[cfg(unix)]
mod commands_record;
#[cfg(unix)]
mod commands_sh;
#[cfg(unix)]
mod commands_vz;
#[cfg(unix)]
mod commands_windows;
mod help;
#[cfg(unix)]
mod mcp;
#[cfg(unix)]
mod mcp_motion;
#[cfg(unix)]
mod mcp_record;
#[cfg(unix)]
mod mcp_schema;
#[cfg(unix)]
mod mcp_screen;
#[cfg(unix)]
mod mcp_tools;

#[cfg(unix)]
use commands::Done;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use twin_core::code::{Code, Failure};

#[cfg(unix)]
fn home() -> PathBuf {
    #[expect(
        clippy::disallowed_methods,
        reason = "the app is where the environment is read (LS-CORE-3)"
    )]
    let (twin_home, user_home) = (std::env::var("TWIN_HOME").ok(), std::env::var("HOME").ok());
    twin_home.map_or_else(
        || PathBuf::from(user_home.unwrap_or_else(|| ".".into())).join(".localix-twin"),
        PathBuf::from,
    )
}

const fn exit_code(code: Code) -> u8 {
    match code {
        Code::Usage => 2,
        Code::NotFound => 3,
        Code::Timeout => 4,
        Code::Exists
        | Code::InvalidName
        | Code::Unreachable
        | Code::Auth
        | Code::Engine
        | Code::Guest
        | Code::Unsupported => 1,
    }
}

fn fail(f: &Failure, json: bool) -> ExitCode {
    if json {
        let v = serde_json::json!({ "error": { "code": f.code.as_str(), "message": f.message } });
        let _ = writeln!(std::io::stdout(), "{v}");
    } else {
        let _ = writeln!(
            std::io::stderr(),
            "twin: {}: {}",
            f.code.as_str(),
            f.message
        );
    }
    ExitCode::from(exit_code(f.code))
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if help::wanted(&argv) {
        let _ = write!(std::io::stdout(), "{}", help::TEXT);
        return ExitCode::SUCCESS;
    }
    let args = match cli::parse(&argv) {
        Ok(a) => a,
        Err((f, json)) => return fail(&f, json),
    };
    match args.command.as_slice() {
        #[cfg(unix)]
        ["mcp"] => {
            mcp::serve(home());
            return ExitCode::SUCCESS;
        }
        ["guest", "serve"] => {
            let announce = |url: &str| {
                let mut out = std::io::stdout();
                let _ = writeln!(out, "listening {url}").and_then(|()| out.flush());
            };
            #[expect(
                clippy::disallowed_methods,
                reason = "the app is where the environment is read (LS-CORE-3)"
            )]
            let user_home = std::env::var("HOME")
                .or_else(|_| std::env::var("USERPROFILE"))
                .ok()
                .map(PathBuf::from);
            return commands_guest::guest(&args, user_home, announce)
                .map_or_else(|f| fail(&f, args.json), |()| ExitCode::SUCCESS);
        }
        _ => {}
    }
    host(&args)
}

/// Built for Windows, `twin` is a guest's agent and nothing else.
#[cfg(not(unix))]
fn host(args: &cli::Args) -> ExitCode {
    let f = Failure::new(
        Code::Unsupported,
        "on Windows twin is a guest's agent: twin guest serve",
    );
    fail(&f, args.json)
}

/// A command run on the host.
#[cfg(unix)]
fn host(args: &cli::Args) -> ExitCode {
    let mut out = std::io::stdout();
    match commands::run(args, home()) {
        Err(f) => fail(&f, args.json),
        Ok(Done::Out(v, text)) => {
            let _ = if args.json {
                writeln!(out, "{v}")
            } else {
                writeln!(out, "{text}")
            };
            ExitCode::SUCCESS
        }
        Ok(Done::Exec(r)) => {
            let _ = out
                .write_all(r.stdout.as_bytes())
                .and_then(|()| out.flush());
            let _ = std::io::stderr().write_all(r.stderr.as_bytes());
            ExitCode::from(u8::try_from(r.exit).unwrap_or(1))
        }
        Ok(Done::Exited(code)) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
    }
}
