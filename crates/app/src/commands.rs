//! Each command of docs/CONTRACT.md §3, over the adapters' operations: what it does and what it
//! answers, as JSON and as text for a person.

use crate::cli::Args;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;
use twin_adapters::agent_server::Agent;
use twin_adapters::engine::{TwinState, check_image};
use twin_adapters::twins::{Space, Twins};
use twin_core::agent_wire::ExecResult;
use twin_core::code::Failure;
use twin_core::geometry::{DEFAULT_MAX, Region, ShotSpec};
use twin_core::name::TwinName;
use twin_core::plan::to_json;
use twin_core::pointer::Button;
use twin_core::record::{Os, Record};

/// What a command answers.
pub(crate) enum Done {
    /// A JSON value and its text for a person.
    Out(Value, String),
    /// A program's result, passed through without `--json`.
    Exec(ExecResult),
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "it is the shape of every arm of `run`"
)]
fn out(v: Value, text: impl Into<String>) -> Result<Done, Failure> {
    Ok(Done::Out(v, text.into()))
}

/// A number from a flag or a positional.
fn num<T: std::str::FromStr<Err: std::fmt::Display>>(what: &str, text: &str) -> Result<T, Failure> {
    text.parse()
        .map_err(|e| Failure::usage(format!("{what} {text:?} is not a number: {e}")))
}

fn opt_num<T: std::str::FromStr<Err: std::fmt::Display>>(
    a: &Args,
    flag: &str,
) -> Result<Option<T>, Failure> {
    a.value(flag).map(|v| num(flag, v)).transpose()
}

fn os_flag(a: &Args) -> Result<Os, Failure> {
    a.value("--os").map_or(Ok(Os::Macos), Os::parse)
}

/// `--space`, the last screenshot's pixels by default.
pub(crate) fn space(text: Option<&str>) -> Result<Space, Failure> {
    match text {
        None | Some("shot") => Ok(Space::Shot),
        Some("screen") => Ok(Space::Screen),
        Some(other) => Err(Failure::usage(format!("--space {other:?}: shot or screen"))),
    }
}

/// A record with its state, as `list` and `show` give it.
#[must_use]
pub(crate) fn described(r: &Record, s: TwinState) -> Value {
    let mut v = r.to_json();
    if let Value::Object(m) = &mut v {
        m.insert("state".into(), json!(s.as_str()));
    }
    v
}

/// Runs the command.
///
/// # Errors
/// The command's failure.
pub(crate) fn run(a: &Args, home: PathBuf) -> Result<Done, Failure> {
    let mut twins = Twins::new(home);
    let name = a.at(0);
    match a.command.as_slice() {
        ["version"] => out(
            json!({ "name": "localix-twin", "version": env!("CARGO_PKG_VERSION") }),
            format!("localix-twin {}", env!("CARGO_PKG_VERSION")),
        ),
        ["attach"] => {
            let screen = a
                .value("--screen")
                .ok_or_else(|| Failure::usage("attach needs --screen <vnc-url>"))?;
            let os = os_flag(a)?;
            let r = twins.attach(name, screen, a.value("--agent"), os)?;
            out(r.to_json(), format!("attached {}", r.name))
        }
        ["list"] => {
            let all = twins.list()?;
            let text = all
                .iter()
                .map(|(r, s)| {
                    format!(
                        "{}\t{}\t{}\t{}",
                        r.name,
                        r.engine.as_str(),
                        r.os.as_str(),
                        s.as_str()
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            out(
                Value::Array(all.iter().map(|(r, s)| described(r, *s)).collect()),
                text,
            )
        }
        ["show"] => {
            let (r, s) = twins.show(name)?;
            let v = described(&r, s);
            out(
                v.clone(),
                serde_json::to_string_pretty(&v).unwrap_or_default(),
            )
        }
        ["rm"] => {
            twins.remove(name)?;
            out(json!({ "removed": name }), format!("removed {name}"))
        }
        ["screenshot" | "click" | "type" | "key" | "scroll" | "drag" | "wait"] => {
            screen(&mut twins, a)
        }
        ["exec" | "put" | "get" | "style"] | ["style", _] => through_agent(&twins, a),
        ["create"] => {
            let from = a
                .value("--from")
                .ok_or_else(|| Failure::usage("create needs --from <image>"))?;
            TwinName::parse(name)?;
            check_image(Path::new(from))?;
            out(json!({ "created": name }), format!("created {name}"))
        }
        ["up"] => twins
            .up(name)
            .and_then(|()| out(json!({ "up": name }), format!("{name} is up"))),
        ["down"] => twins
            .down(name)
            .and_then(|()| out(json!({ "down": name }), format!("{name} is down"))),
        ["bench"] => {
            let v = twin_adapters::bench::run()?;
            out(
                v.clone(),
                serde_json::to_string_pretty(&v).unwrap_or_default(),
            )
        }
        other => Err(Failure::usage(format!("no command {}", other.join(" ")))),
    }
}

/// The commands that drive the screen.
fn screen(twins: &mut Twins, a: &Args) -> Result<Done, Failure> {
    let name = a.at(0);
    match a.command.as_slice() {
        ["screenshot"] => screenshot(twins, a),
        ["click"] => {
            let button = a
                .value("--button")
                .map_or(Some(Button::Left), Button::parse)
                .ok_or_else(|| Failure::usage("--button: left, right or middle"))?;
            let at = (num("x", a.at(1))?, num("y", a.at(2))?);
            let (x, y) = twins.click(
                name,
                at,
                button,
                a.has("--double"),
                space(a.value("--space"))?,
            )?;
            out(json!({ "x": x, "y": y }), format!("clicked at {x},{y}"))
        }
        ["type"] => {
            twins.type_text(name, a.at(1))?;
            out(json!({ "typed": a.at(1).chars().count() }), "typed")
        }
        ["key"] => {
            twins.key(name, a.at(1))?;
            out(json!({ "key": a.at(1) }), format!("pressed {}", a.at(1)))
        }
        ["scroll"] => {
            let at = (num("x", a.at(1))?, num("y", a.at(2))?);
            twins.scroll(
                name,
                at,
                num("dy", a.at(3))?,
                opt_num(a, "--dx")?.unwrap_or(0),
                space(a.value("--space"))?,
            )?;
            out(json!({ "scrolled": true }), "scrolled")
        }
        ["drag"] => {
            let from = (num("x1", a.at(1))?, num("y1", a.at(2))?);
            let to = (num("x2", a.at(3))?, num("y2", a.at(4))?);
            twins.drag(name, from, to, space(a.value("--space"))?)?;
            out(json!({ "dragged": true }), "dragged")
        }
        ["wait"] => {
            let idle = opt_num(a, "--idle")?.unwrap_or(500);
            let timeout = opt_num(a, "--timeout")?.unwrap_or(10_000);
            twins.wait(
                name,
                Duration::from_millis(idle),
                Duration::from_millis(timeout),
            )?;
            out(json!({ "idle": idle }), "the screen is still")
        }
        other => Err(Failure::usage(format!("no command {}", other.join(" ")))),
    }
}

/// The commands that go through the agent, and style plans.
fn through_agent(twins: &Twins, a: &Args) -> Result<Done, Failure> {
    let name = a.at(0);
    match a.command.as_slice() {
        ["exec"] => {
            let r = twins.exec(name, &a.rest, a.value("--cwd"), opt_num(a, "--timeout")?)?;
            if a.json {
                out(exec_json(&r), "")
            } else {
                Ok(Done::Exec(r))
            }
        }
        ["put"] => {
            twins.put(name, a.at(1), a.at(2))?;
            out(json!({ "put": a.at(2) }), format!("copied to {}", a.at(2)))
        }
        ["get"] => {
            twins.get(name, a.at(1), a.at(2))?;
            out(json!({ "got": a.at(2) }), format!("copied to {}", a.at(2)))
        }
        ["style", "plan"] => {
            let os = os_flag(a)?;
            let steps = Twins::style_plan(Path::new(name), os)?;
            let v = to_json(os, &steps);
            out(
                v.clone(),
                serde_json::to_string_pretty(&v).unwrap_or_default(),
            )
        }
        ["style", "apply"] => {
            let steps = twins.style_apply(name, Path::new(a.at(1)))?;
            out(
                json!({ "applied": steps.len() }),
                format!("applied {} step(s)", steps.len()),
            )
        }
        other => Err(Failure::usage(format!("no command {}", other.join(" ")))),
    }
}

/// An exec's result as JSON.
#[must_use]
pub(crate) fn exec_json(r: &ExecResult) -> Value {
    let mut v = json!({ "exit": r.exit, "stdout": r.stdout, "stderr": r.stderr, "ms": r.ms });
    if r.truncated
        && let Value::Object(m) = &mut v
    {
        m.insert("truncated".into(), json!(true));
    }
    v
}

fn screenshot(twins: &mut Twins, a: &Args) -> Result<Done, Failure> {
    let spec = ShotSpec {
        region: a.value("--region").map(Region::parse).transpose()?,
        scale: opt_num(a, "--scale")?,
        max: opt_num(a, "--max")?.unwrap_or(DEFAULT_MAX),
    };
    let shot = twins.screenshot(a.at(0), &spec, a.value("-o").map(PathBuf::from))?;
    let path = shot.path.display().to_string();
    out(shot_json(&path, &shot.shot, shot.ms), path)
}

/// A screenshot's description.
#[must_use]
pub(crate) fn shot_json(path: &str, s: &twin_core::geometry::Shot, ms: u64) -> Value {
    json!({ "path": path, "width": s.width, "height": s.height, "screenWidth": s.screen_width, "screenHeight": s.screen_height, "scale": s.scale, "ms": ms })
}

/// Serves the agent: prints where, then answers until killed.
///
/// # Errors
/// `usage` without `--listen`, or binding's failure.
pub(crate) fn guest(a: &Args, announce: impl FnOnce(&str)) -> Result<(), Failure> {
    let listen = a
        .value("--listen")
        .ok_or_else(|| Failure::usage("guest serve needs --listen <url>"))?;
    let agent = Agent::bind(listen)?;
    announce(&agent.url());
    agent.serve();
    Ok(())
}
