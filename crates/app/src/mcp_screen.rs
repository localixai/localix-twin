//! The MCP tools that drive a twin's screen (docs/CONTRACT.md T30, T31): screenshots, clicks,
//! keys, scrolls, drags and waits, their points read in the last full screenshot's pixels unless
//! `space` is `screen`.

use crate::commands::space;
use crate::mcp_tools::{arg, opt_u64, text};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use std::time::Duration;
use twin_adapters::twins::Twins;
use twin_core::code::Failure;
use twin_core::geometry::{DEFAULT_MAX, Region, ShotSpec};
use twin_core::pointer::Button;

fn f(args: &Value, key: &str) -> Result<f64, Failure> {
    args.get(key)
        .and_then(Value::as_f64)
        .ok_or_else(|| Failure::usage(format!("{key} is required as a number")))
}

fn whole(args: &Value, key: &str) -> i32 {
    args.get(key).and_then(Value::as_f64).map_or(0, |v| {
        i32::try_from(twin_core::geometry::to_u32(v.abs().round()))
            .map_or(0, |m| if v < 0.0 { -m } else { m })
    })
}

/// The tools that drive the screen.
pub(crate) fn screen(twins: &mut Twins, tool: &str, a: &Value) -> Result<Vec<Value>, Failure> {
    let pt = |x: &str, y: &str| -> Result<(f64, f64), Failure> { Ok((f(a, x)?, f(a, y)?)) };
    let sp = || space(a.get("space").and_then(Value::as_str));
    match tool {
        "twin_screenshot" => {
            let spec = ShotSpec {
                region: a
                    .get("region")
                    .and_then(Value::as_str)
                    .map(Region::parse)
                    .transpose()?,
                scale: a.get("scale").and_then(Value::as_f64),
                max: opt_u64(a, "max")
                    .map_or(DEFAULT_MAX, |m| u32::try_from(m).unwrap_or(DEFAULT_MAX)),
            };
            let out = twins.screenshot(arg(a, "name")?, &spec, sp()?, None)?;
            let s = out.shot;
            let r = s.region;
            let clicks = if spec.region.is_some() {
                format!(
                    "a region (screen pixels {},{},{},{}) to look at; clicks stay in the last full screenshot's pixels",
                    r.x, r.y, r.w, r.h
                )
            } else {
                "click coordinates are in this image's pixels".to_owned()
            };
            let about = format!(
                "{}x{} screenshot of the {}x{} screen, scale {}; {clicks}. Saved to {}",
                s.width,
                s.height,
                s.screen_width,
                s.screen_height,
                s.scale,
                out.path.display()
            );
            Ok(vec![
                json!({ "type": "image", "mimeType": "image/png", "data": STANDARD.encode(&out.png) }),
                text(about),
            ])
        }
        "twin_click" => {
            let button = a
                .get("button")
                .and_then(Value::as_str)
                .map_or(Some(Button::Left), Button::parse)
                .ok_or_else(|| Failure::usage("button: left, right or middle"))?;
            let double = a.get("double").and_then(Value::as_bool).unwrap_or(false);
            let ((x, y), used) =
                twins.click(arg(a, "name")?, pt("x", "y")?, button, double, sp()?)?;
            Ok(vec![text(format!(
                "clicked at screen {x},{y} (read in {} pixels)",
                used.as_str()
            ))])
        }
        "twin_type" => twins
            .type_text(arg(a, "name")?, arg(a, "text")?)
            .map(|()| vec![text("typed")]),
        "twin_key" => twins
            .key(arg(a, "name")?, arg(a, "combo")?)
            .map(|()| vec![text("pressed")]),
        "twin_scroll" => twins
            .scroll(
                arg(a, "name")?,
                pt("x", "y")?,
                whole(a, "dy"),
                whole(a, "dx"),
                sp()?,
            )
            .map(|()| vec![text("scrolled")]),
        "twin_drag" => twins
            .drag(arg(a, "name")?, pt("x1", "y1")?, pt("x2", "y2")?, sp()?)
            .map(|()| vec![text("dragged")]),
        "twin_wait" => {
            let idle = opt_u64(a, "idle").unwrap_or(500);
            let timeout = opt_u64(a, "timeout").unwrap_or(10_000);
            twins
                .wait(
                    arg(a, "name")?,
                    Duration::from_millis(idle),
                    Duration::from_millis(timeout),
                )
                .map(|()| vec![text("the screen is still")])
        }
        other => Err(Failure::usage(format!("unknown tool {other}"))),
    }
}
