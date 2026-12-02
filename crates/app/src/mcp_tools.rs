//! The MCP tools (docs/CONTRACT.md T30-T32): one per command, arguments named as the command's
//! in camelCase, each with a JSON Schema. A failing tool answers `isError` with its code; the
//! connection lives on.

use crate::commands::{exec_json, space};
pub(crate) use crate::mcp_schema::tools;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use std::time::Duration;
use twin_adapters::clock;
use twin_adapters::engine::{Down, Up};
use twin_adapters::twins::Twins;
use twin_core::bundle::Size;
use twin_core::code::Failure;
use twin_core::geometry::{DEFAULT_MAX, Region, ShotSpec};
use twin_core::plan::to_json;
use twin_core::pointer::Button;
use twin_core::profile::Profile;
use twin_core::record::Os;
use twin_core::styling;

fn text(t: impl Into<String>) -> Value {
    json!({ "type": "text", "text": t.into() })
}

/// Runs a tool and shapes its result.
pub(crate) fn call(twins: &mut Twins, tool: &str, args: &Value) -> Value {
    match dispatch(twins, tool, args) {
        Ok(content) => json!({ "content": content }),
        Err(f) => {
            json!({ "content": [text(format!("{}: {}", f.code.as_str(), f.message))], "isError": true })
        }
    }
}

fn arg<'a>(args: &'a Value, key: &str) -> Result<&'a str, Failure> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| Failure::usage(format!("{key} is required")))
}

fn f(args: &Value, key: &str) -> Result<f64, Failure> {
    args.get(key)
        .and_then(Value::as_f64)
        .ok_or_else(|| Failure::usage(format!("{key} is required as a number")))
}

fn opt_u64(args: &Value, key: &str) -> Option<u64> {
    args.get(key)
        .and_then(Value::as_f64)
        .map(|v| twin_core::geometry::to_u32(v.round()).into())
}

fn whole(args: &Value, key: &str) -> i32 {
    args.get(key).and_then(Value::as_f64).map_or(0, |v| {
        i32::try_from(twin_core::geometry::to_u32(v.abs().round()))
            .map_or(0, |m| if v < 0.0 { -m } else { m })
    })
}

fn dispatch(twins: &mut Twins, tool: &str, a: &Value) -> Result<Vec<Value>, Failure> {
    match tool {
        "twin_list" | "twin_show" | "twin_rm" | "twin_images" | "twin_attach" | "twin_create"
        | "twin_up" | "twin_down" => lifecycle(twins, tool, a),
        "twin_screenshot" | "twin_click" | "twin_type" | "twin_key" | "twin_scroll"
        | "twin_drag" | "twin_wait" => screen(twins, tool, a),
        "twin_exec" => {
            let argv: Vec<String> =
                serde_json::from_value(a.get("argv").cloned().unwrap_or_default())
                    .map_err(|e| Failure::usage(format!("argv: {e}")))?;
            let r = twins.exec(
                arg(a, "name")?,
                &argv,
                a.get("cwd").and_then(Value::as_str),
                opt_u64(a, "timeout"),
            )?;
            Ok(vec![
                text(format!(
                    "exit {}\n--- stdout\n{}--- stderr\n{}",
                    r.exit, r.stdout, r.stderr
                )),
                text(exec_json(&r).to_string()),
            ])
        }
        "twin_put" => twins
            .put(arg(a, "name")?, arg(a, "local")?, arg(a, "remote")?)
            .map(|()| vec![text("copied in")]),
        "twin_get" => twins
            .get(arg(a, "name")?, arg(a, "remote")?, arg(a, "local")?)
            .map(|()| vec![text("copied out")]),
        "twin_style" => style(twins, a),
        other => Err(Failure::usage(format!("unknown tool {other}"))),
    }
}

/// The tools that make, start, stop, describe and remove twins.
fn lifecycle(twins: &mut Twins, tool: &str, a: &Value) -> Result<Vec<Value>, Failure> {
    match tool {
        "twin_list" => {
            let now = clock::unix_now();
            let all: Vec<Value> = twins
                .all_details()?
                .iter()
                .map(|d| d.to_json(now))
                .collect();
            Ok(vec![text(
                serde_json::to_string_pretty(&all).unwrap_or_default(),
            )])
        }
        "twin_show" => {
            let (d, now) = (twins.details(arg(a, "name")?)?, clock::unix_now());
            Ok(vec![text(d.card(now)), text(d.to_json(now).to_string())])
        }
        "twin_rm" => {
            let name = arg(a, "name")?;
            twins.remove(name)?;
            Ok(vec![text(format!("removed {name}"))])
        }
        "twin_images" => Ok(vec![text(
            serde_json::to_string_pretty(&crate::commands_vz::images_json(twins))
                .unwrap_or_default(),
        )]),
        "twin_attach" => {
            let os = a
                .get("os")
                .and_then(Value::as_str)
                .map_or(Ok(Os::Macos), Os::parse)?;
            let r = twins.attach(
                arg(a, "name")?,
                arg(a, "screen")?,
                a.get("agent").and_then(Value::as_str),
                os,
            )?;
            Ok(vec![text(format!("attached {}", r.name))])
        }
        "twin_create" => {
            let size = Size {
                cpus: a
                    .get("cpus")
                    .and_then(Value::as_u64)
                    .map(|c| u32::try_from(c).unwrap_or(u32::MAX)),
                memory_mib: a.get("memoryMib").and_then(Value::as_u64),
            };
            twins
                .create(arg(a, "name")?, arg(a, "from")?, size)
                .map(|r| vec![text(format!("created {}", r.name))])
        }
        "twin_up" => {
            let fresh = a.get("fresh").and_then(Value::as_bool).unwrap_or(false);
            let name = arg(a, "name")?;
            twins.up(
                name,
                &Up {
                    fresh,
                    shares: Vec::new(),
                },
            )?;
            if a.get("wait").and_then(Value::as_bool).unwrap_or(false) {
                let d = twins.wait_ready(name, Duration::from_secs(180))?;
                return Ok(vec![text(format!(
                    "{name} is up and ready in {:.1} s",
                    d.as_secs_f64()
                ))]);
            }
            let (r, _) = twins.show(name)?;
            Ok(vec![text(format!("{name} is up: {}", r.screen.as_str()))])
        }
        "twin_down" => {
            let how = match a.get("how").and_then(Value::as_str) {
                None | Some("stop") => Down::Stop,
                Some("suspend") => Down::Suspend,
                Some("kill") => Down::Kill,
                Some(other) => {
                    return Err(Failure::usage(format!(
                        "how {other:?}: stop, suspend or kill"
                    )));
                }
            };
            twins
                .down(arg(a, "name")?, how)
                .map(|()| vec![text("down")])
        }
        other => Err(Failure::usage(format!("unknown tool {other}"))),
    }
}

/// The tools that drive the screen.
fn screen(twins: &mut Twins, tool: &str, a: &Value) -> Result<Vec<Value>, Failure> {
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
            let out = twins.screenshot(arg(a, "name")?, &spec, None)?;
            let s = out.shot;
            let about = format!(
                "{}x{} screenshot of the {}x{} screen, scale {}; click coordinates are in this image's pixels. Saved to {}",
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
            let (x, y) = twins.click(arg(a, "name")?, pt("x", "y")?, button, double, sp()?)?;
            Ok(vec![text(format!("clicked at screen {x},{y}"))])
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

fn style(twins: &Twins, a: &Value) -> Result<Vec<Value>, Failure> {
    let profile = Profile::from_json(
        &a.get("profile")
            .cloned()
            .unwrap_or_else(|| json!({}))
            .to_string(),
    )?;
    if a.get("apply").and_then(Value::as_bool) == Some(false) {
        let os = a
            .get("os")
            .and_then(Value::as_str)
            .map_or(Ok(Os::Macos), Os::parse)?;
        let steps = styling::plan(os, &profile)?;
        return Ok(vec![text(to_json(os, &steps).to_string())]);
    }
    let steps = twins.apply_profile(arg(a, "name")?, &profile)?;
    Ok(vec![text(format!(
        "applied {} step(s): {}",
        steps.len(),
        steps
            .iter()
            .map(|s| s.id.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    ))])
}
