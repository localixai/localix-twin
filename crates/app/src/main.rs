//! `twin`: localix-twin's one binary (docs/CONTRACT.md §3). It reads the command line, runs the
//! command, and maps a failure to its exit code in one place (LS-ERR-2): usage 2, not found 3,
//! timeout 4, anything else 1. With `--json` stdout holds exactly one JSON value.

mod cli;
mod commands;
mod commands_guest;
mod commands_image;
mod commands_motion;
mod commands_record;
mod commands_setup;
mod commands_sh;
mod commands_vz;
mod help;
mod mcp;
mod mcp_motion;
mod mcp_record;
mod mcp_schema;
mod mcp_screen;
mod mcp_tools;

use commands::Done;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use twin_core::code::{Code, Failure};

fn home() -> PathBuf {
    #[expect(
        clippy::disallowed_methods,
        reason = "the app is where the environment is read (LS-CORE-3)"
    )]
    let (twin_home, user_home) = (std::env::var("TWIN_HOME").ok(), std::env::var("HOME").ok());
    twin_home.map_or_else(
        || {
            let home = PathBuf::from(user_home.unwrap_or_else(|| ".".into())).join(".localix-twin");
            twin_adapters::store::close_default_home(&home);
            home
        },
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
        | Code::Unsupported
        | Code::Consent => 1,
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
        ["mcp"] => {
            mcp::serve(home());
            return ExitCode::SUCCESS;
        }
        // Standard output is the stream's alone, `--json` or not (T68).
        ["view"] => {
            let shown = twin_adapters::twins::Twins::new(home()).view(
                args.at(0),
                std::io::stdin(),
                std::io::stdout(),
            );
            return shown.map_or_else(|f| fail(&f, false), |()| ExitCode::SUCCESS);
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
            let user_home = std::env::var("HOME").ok().map(PathBuf::from);
            return commands_guest::guest(&args, user_home, announce)
                .map_or_else(|f| fail(&f, args.json), |()| ExitCode::SUCCESS);
        }
        _ => {}
    }
    let mut out = std::io::stdout();
    match commands::run(&args, home()) {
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
