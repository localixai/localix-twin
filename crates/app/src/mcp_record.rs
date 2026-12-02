//! The MCP tools that record a twin's screen into a folder on this Mac and work its recordings
//! (docs/CONTRACT.md T49, T51, T52, T30): `twin_record_start`, `twin_record_stop`,
//! `twin_record_status`, `twin_record_camera`, `twin_record_sheet`.

use crate::commands_record::{filmed, hevc, range, sheet_json, stopped};
use crate::mcp_tools::{arg, opt_u64, text};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use twin_adapters::twins::Twins;
use twin_adapters::twins_film::{self, Cut};
use twin_adapters::twins_record::Status;
use twin_adapters::twins_sheet;
use twin_core::agent_wire::Recording;
use twin_core::camera::Lens;
use twin_core::code::Failure;

/// Whether this call is one of these tools.
#[must_use]
pub(crate) fn wants(tool: &str) -> bool {
    matches!(
        tool,
        "twin_record_start"
            | "twin_record_stop"
            | "twin_record_status"
            | "twin_record_camera"
            | "twin_record_sheet"
    )
}

/// Runs the call.
///
/// # Errors
/// As the operation.
pub(crate) fn call(twins: &Twins, tool: &str, a: &Value) -> Result<Vec<Value>, Failure> {
    let lens = || {
        Lens::pick(
            a.get("preset").and_then(Value::as_str),
            a.get("zoom").and_then(Value::as_f64),
            a.get("aspect").and_then(Value::as_str),
        )
    };
    let out = || a.get("out").and_then(Value::as_str).map(PathBuf::from);
    if tool == "twin_record_camera" {
        let cut = Cut {
            lens: lens()?,
            hevc: hevc(a.get("codec").and_then(Value::as_str))?,
            range: range(opt_u64(a, "from"), opt_u64(a, "to")),
            out: out(),
            keep_pauses: a.get("keepPauses").and_then(Value::as_bool) == Some(true),
        };
        let f = twins_film::film(Path::new(arg(a, "path")?), &cut)?;
        return Ok(vec![text(filmed(&f).to_string())]);
    }
    if tool == "twin_record_sheet" {
        let count = opt_u64(a, "count").map_or(Ok(12), usize::try_from);
        let width = opt_u64(a, "width").map_or(Ok(320), u32::try_from);
        let (Ok(count), Ok(width)) = (count, width) else {
            return Err(Failure::usage("count is 1 to 48, width 120 to 960"));
        };
        let s = twins_sheet::sheet(Path::new(arg(a, "path")?), count, width, out())?;
        let png = std::fs::read(&s.path)
            .map_err(|e| Failure::usage(format!("{}: {e}", s.path.display())))?;
        return Ok(vec![
            json!({ "type": "image", "mimeType": "image/png", "data": STANDARD.encode(png) }),
            text(sheet_json(&s).to_string()),
        ]);
    }
    let name = arg(a, "name")?;
    let answer = match tool {
        "twin_record_start" => {
            let r = Recording::new(
                opt_u64(a, "fps"),
                a.get("cursor").and_then(Value::as_bool),
                a.get("codec").and_then(Value::as_str),
                a.get("clicks").and_then(Value::as_bool),
            )?;
            let camera = a.get("camera").and_then(Value::as_bool) == Some(true)
                || a.get("zoom").is_some()
                || a.get("aspect").is_some();
            let lens = camera.then(lens).transpose()?;
            let s = twins.record_start(name, Path::new(arg(a, "to")?), r, lens)?;
            json!({ "path": s.path.display().to_string(), "pid": s.pid })
        }
        "twin_record_stop" => stopped(&twins.record_stop(name)?),
        _ => match twins.record_status(name)? {
            Status::Idle => json!({ "recording": false }),
            Status::Recording { path, bytes, ms } => json!({
                "recording": true, "path": path.display().to_string(), "bytes": bytes, "ms": ms
            }),
        },
    };
    Ok(vec![text(answer.to_string())])
}
