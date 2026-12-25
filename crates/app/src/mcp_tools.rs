//! The MCP tools (docs/CONTRACT.md T30-T32): one for each command an agent needs, arguments
//! named as the command's in camelCase, each with a JSON Schema. A failing tool answers `isError`
//! with its code; the connection lives on.

use crate::commands_record::with_recording;
pub(crate) use crate::mcp_schema::tools;
use serde_json::{Value, json};
use std::io::Write;
use std::time::Duration;
use twin_adapters::clock;
use twin_adapters::engine::{Down, Up};
use twin_adapters::twins::Twins;
use twin_adapters::twins_record::Recorded;
use twin_adapters::twins_tree::Copied;
use twin_core::agent_wire::ExecResult;
use twin_core::bundle::{DisplaySize, Size};
use twin_core::code::Failure;
use twin_core::excerpt::excerpt;
use twin_core::plan::to_json;
use twin_core::profile::Profile;
use twin_core::record::Os;
use twin_core::styling;

pub(crate) fn text(t: impl Into<String>) -> Value {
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

pub(crate) fn arg<'a>(args: &'a Value, key: &str) -> Result<&'a str, Failure> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| Failure::usage(format!("{key} is required")))
}

pub(crate) fn opt_u64(args: &Value, key: &str) -> Option<u64> {
    args.get(key)
        .and_then(Value::as_f64)
        .map(|v| twin_core::geometry::to_u32(v.round()).into())
}

fn dispatch(twins: &mut Twins, tool: &str, a: &Value) -> Result<Vec<Value>, Failure> {
    match tool {
        "twin_list" | "twin_show" | "twin_rm" | "twin_images" | "twin_attach" | "twin_create"
        | "twin_up" | "twin_down" => lifecycle(twins, tool, a),
        t if crate::mcp_motion::wants(t, a) => crate::mcp_motion::call(twins, tool, a),
        t if crate::mcp_record::wants(t) => crate::mcp_record::call(twins, tool, a),
        "twin_screenshot" | "twin_click" | "twin_type" | "twin_key" | "twin_scroll"
        | "twin_drag" | "twin_wait" => crate::mcp_screen::screen(twins, tool, a),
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
            Ok(vec![text(ran(&r))])
        }
        "twin_put" => twins
            .put(arg(a, "name")?, arg(a, "local")?, arg(a, "remote")?)
            .map(|c| {
                vec![text(format!(
                    "copied in{}",
                    if c == Copied::Dir {
                        " (a directory, whole)"
                    } else {
                        ""
                    }
                ))]
            }),
        "twin_get" => twins
            .get(arg(a, "name")?, arg(a, "remote")?, arg(a, "local")?)
            .map(|c| {
                vec![text(format!(
                    "copied out{}",
                    if c == Copied::Dir {
                        " (a directory, whole)"
                    } else {
                        ""
                    }
                ))]
            }),
        "twin_style" => style(twins, a),
        "twin_permissions" => twins
            .permissions(arg(a, "name")?)
            .map(|p| vec![text(p.lines())]),
        other => Err(Failure::usage(format!("unknown tool {other}"))),
    }
}

/// The tools that make, start, stop, describe and remove twins.
fn lifecycle(twins: &mut Twins, tool: &str, a: &Value) -> Result<Vec<Value>, Failure> {
    match tool {
        "twin_list" => {
            let now = clock::unix_now();
            let all = twin_core::details::list_json(&twins.all_details()?, now);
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
            let recorded = twins.remove(name)?;
            Ok(vec![said(format!("removed {name}"), recorded)])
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
        "twin_create" => create(twins, a),
        "twin_up" => {
            let fresh = a.get("fresh").and_then(Value::as_bool).unwrap_or(false);
            let name = arg(a, "name")?;
            // From before `up`: a phone's runner boots its device before `up` returns.
            let started = clock::now();
            twins.up(
                name,
                &Up {
                    fresh,
                    shares: Vec::new(),
                },
            )?;
            if a.get("wait").and_then(Value::as_bool).unwrap_or(false) {
                let within = opt_u64(a, "timeout").unwrap_or(180_000);
                twins.wait_ready(name, Duration::from_millis(within))?;
                return Ok(vec![text(format!(
                    "{name} is up and ready in {:.1} s",
                    started.elapsed().as_secs_f64()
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
            let recorded = twins.down(arg(a, "name")?, how)?;
            Ok(vec![said("down".into(), recorded)])
        }
        other => Err(Failure::usage(format!("unknown tool {other}"))),
    }
}

/// What `twin_exec` answers: the program's output once, the middle of a long one left out, and
/// then how to read it (T30).
fn ran(r: &ExecResult) -> String {
    let (out, err) = (excerpt(&r.stdout), excerpt(&r.stderr));
    let cut = out != r.stdout || err != r.stderr;
    // An output with no line end of its own must not run into the next heading.
    let gap = if out.is_empty() || out.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    let mut said = format!(
        "exit {}, {} ms\n--- stdout\n{out}{gap}--- stderr\n{err}",
        r.exit, r.ms
    );
    if r.truncated {
        said.push_str("\n[past 16 MiB of a stream nothing was kept]");
    }
    if cut {
        said.push_str(
            "\n[to read what was left out, run it again with its output into a file in the twin \
             (`... > /tmp/out.txt 2>&1` in a shell) and read the part you need with `grep` or \
             `sed -n`, or take the file with twin_get]",
        );
    }
    said
}

/// `line` for `twin_down` and `twin_rm`, with the recording they ended first.
fn said(line: String, recorded: Recorded) -> Value {
    let (_, line) = with_recording(json!({}), line, recorded);
    text(line)
}

fn style(twins: &Twins, a: &Value) -> Result<Vec<Value>, Failure> {
    let profile = Profile::from_json(
        &a.get("profile")
            .cloned()
            .unwrap_or_else(|| json!({}))
            .to_string(),
    )?;
    if a.get("apply").and_then(Value::as_bool) == Some(false) {
        let os = match a.get("os").and_then(Value::as_str) {
            Some(os) => Os::parse(os)?,
            None => twins.record(arg(a, "name")?)?.os,
        };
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

/// `twin_create` (T55): a twin of the OS asked for, or from the source named.
fn create(twins: &mut Twins, a: &Value) -> Result<Vec<Value>, Failure> {
    let size = Size {
        cpus: a
            .get("cpus")
            .and_then(Value::as_u64)
            .map(|c| u32::try_from(c).unwrap_or(u32::MAX)),
        memory_mib: a.get("memoryMib").and_then(Value::as_u64),
        display: a
            .get("display")
            .and_then(Value::as_str)
            .map(DisplaySize::parse)
            .transpose()?,
    };
    let os = a
        .get("os")
        .and_then(Value::as_str)
        .map(Os::parse)
        .transpose()?;
    let from = a.get("from").and_then(Value::as_str);
    let linux =
        twin_adapters::twins_linux::LinuxInstall::standard(crate::commands_vz::guest_linux());
    let (r, from) = twins.create_for(arg(a, "name")?, (from, os), size, &linux, &|l| {
        let _ = writeln!(std::io::stderr(), "{l}");
    })?;
    Ok(vec![text(format!(
        "created {} ({}) from {from}",
        r.name,
        r.os.as_str()
    ))])
}
