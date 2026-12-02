//! The commands that drive a twin as a person would (docs/CONTRACT.md T46 to T48): `move`, the
//! gliding forms of `click` and `drag`, paced `type`, and `do`, a list of steps in one session.

use crate::cli::Args;
use crate::commands::{Done, num, opt_num, out, space};
use serde_json::json;
use std::io::Read as _;
use twin_adapters::twins::Twins;
use twin_core::code::Failure;
use twin_core::pointer::Button;
use twin_core::steps;

/// Whether this command line is one of these: `move`, `do`, or a screen command with `--glide`
/// or `--cps`.
#[must_use]
pub(crate) fn wants(a: &Args) -> bool {
    match a.command.as_slice() {
        ["move" | "do"] => true,
        ["click" | "drag"] => a.value("--glide").is_some(),
        ["type"] => a.value("--cps").is_some(),
        _ => false,
    }
}

/// Runs it.
///
/// # Errors
/// As the command's operation.
pub(crate) fn run(twins: &mut Twins, a: &Args) -> Result<Done, Failure> {
    let name = a.at(0);
    let glide: Option<u32> = opt_num(a, "--glide")?;
    let sp = space(a.value("--space"))?;
    match a.command.as_slice() {
        ["move"] => {
            let at = (num("x", a.at(1))?, num("y", a.at(2))?);
            let ((x, y), ms) = twins.move_to(name, at, glide, sp)?;
            out(
                json!({ "x": x, "y": y, "ms": ms }),
                format!("moved to screen {x},{y} in {ms} ms"),
            )
        }
        ["click"] => {
            let button = a
                .value("--button")
                .map_or(Some(Button::Left), Button::parse)
                .ok_or_else(|| Failure::usage("--button: left, right or middle"))?;
            let at = (num("x", a.at(1))?, num("y", a.at(2))?);
            let ((x, y), ms) =
                twins.click_gliding(name, at, button, a.has("--double"), sp, glide.unwrap_or(0))?;
            out(
                json!({ "x": x, "y": y, "ms": ms }),
                format!("glided and clicked at screen {x},{y}"),
            )
        }
        ["drag"] => {
            let from = (num("x1", a.at(1))?, num("y1", a.at(2))?);
            let to = (num("x2", a.at(3))?, num("y2", a.at(4))?);
            let ms = twins.drag_gliding(name, from, to, sp, glide.unwrap_or(0))?;
            out(
                json!({ "dragged": true, "ms": ms }),
                format!("dragged in {ms} ms"),
            )
        }
        ["type"] => {
            let cps: u32 = opt_num(a, "--cps")?.unwrap_or(0);
            let ms = twins.type_paced(name, a.at(1), cps)?;
            let n = a.at(1).chars().count();
            out(
                json!({ "typed": n, "ms": ms }),
                format!("typed {n} characters in {ms} ms"),
            )
        }
        _ => run_steps(twins, a),
    }
}

fn run_steps(twins: &mut Twins, a: &Args) -> Result<Done, Failure> {
    let text = match a.at(1) {
        "-" => {
            let mut s = String::new();
            std::io::stdin()
                .read_to_string(&mut s)
                .map_err(|e| Failure::usage(format!("cannot read the steps from stdin: {e}")))?;
            s
        }
        path => std::fs::read_to_string(path)
            .map_err(|e| Failure::usage(format!("cannot read the steps from {path}: {e}")))?,
    };
    let list = steps::parse(&text)?;
    let done = twins.run_steps(a.at(0), &list)?;
    let n = done.steps.len();
    out(
        json!({ "steps": done.steps, "ms": done.ms }),
        format!("{n} steps in {} ms", done.ms),
    )
}
