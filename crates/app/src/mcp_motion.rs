//! The MCP tools that drive a twin as a person would (docs/CONTRACT.md T46 to T48, T30):
//! `twin_move`, `twin_do`, and `twin_click`, `twin_drag` and `twin_type` given `glide` or `cps`.

use crate::mcp_tools::{arg, opt_u64, text};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use twin_adapters::twins::{Space, Twins};
use twin_core::code::Failure;
use twin_core::pointer::Button;
use twin_core::steps;

/// Whether this call is one of these tools.
#[must_use]
pub(crate) fn wants(tool: &str, a: &Value) -> bool {
    match tool {
        "twin_move" | "twin_do" => true,
        "twin_click" | "twin_drag" => a.get("glide").is_some(),
        "twin_type" => a.get("cps").is_some(),
        _ => false,
    }
}

fn number(a: &Value, key: &str) -> Result<f64, Failure> {
    a.get(key)
        .and_then(Value::as_f64)
        .ok_or_else(|| Failure::usage(format!("{key}: a number")))
}

fn ms(a: &Value, key: &str) -> Result<Option<u32>, Failure> {
    opt_u64(a, key)
        .map(|v| u32::try_from(v).map_err(|e| Failure::usage(format!("{key}: {e}"))))
        .transpose()
}

fn space(a: &Value) -> Result<Space, Failure> {
    match a.get("space").and_then(Value::as_str) {
        None | Some("shot") => Ok(Space::Shot),
        Some("screen") => Ok(Space::Screen),
        Some(o) => Err(Failure::usage(format!("space {o:?}: shot or screen"))),
    }
}

/// Runs the call.
///
/// # Errors
/// As the operation.
pub(crate) fn call(twins: &mut Twins, tool: &str, a: &Value) -> Result<Vec<Value>, Failure> {
    let name = arg(a, "name")?;
    let glide = ms(a, "glide")?;
    let pt = |x: &str, y: &str| Ok::<_, Failure>((number(a, x)?, number(a, y)?));
    match tool {
        "twin_move" => {
            let ((x, y), t) = twins.move_to(name, pt("x", "y")?, glide, space(a)?)?;
            Ok(vec![text(format!("moved to screen {x},{y} in {t} ms"))])
        }
        "twin_click" => {
            let button = a
                .get("button")
                .and_then(Value::as_str)
                .map_or(Some(Button::Left), Button::parse)
                .ok_or_else(|| Failure::usage("button: left, right or middle"))?;
            let double = a.get("double").and_then(Value::as_bool).unwrap_or(false);
            let ((x, y), t) = twins.click_gliding(
                name,
                pt("x", "y")?,
                button,
                double,
                space(a)?,
                glide.unwrap_or(0),
            )?;
            Ok(vec![text(format!(
                "glided {t} ms and clicked at screen {x},{y}"
            ))])
        }
        "twin_drag" => {
            let t = twins.drag_gliding(
                name,
                pt("x1", "y1")?,
                pt("x2", "y2")?,
                space(a)?,
                glide.unwrap_or(0),
            )?;
            Ok(vec![text(format!("dragged in {t} ms"))])
        }
        "twin_type" => {
            let cps = ms(a, "cps")?.unwrap_or(0);
            let t = twins.type_paced(name, arg(a, "text")?, cps)?;
            Ok(vec![text(format!("typed in {t} ms"))])
        }
        _ => {
            let list = a
                .get("steps")
                .ok_or_else(|| Failure::usage("steps: a list of steps"))?;
            let done = twins.run_steps(name, &steps::parse(&list.to_string())?)?;
            let mut content = vec![text(
                json!({ "steps": done.steps, "ms": done.ms }).to_string(),
            )];
            if let Some(png) = done.last_png {
                content.push(json!({ "type": "image", "mimeType": "image/png", "data": STANDARD.encode(&png) }));
            }
            Ok(content)
        }
    }
}
