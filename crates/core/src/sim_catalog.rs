//! Which iOS Simulator device an iOS twin is (docs/CONTRACT.md T61), read from what `simctl list
//! runtimes -j` prints: the newest available iOS runtime, and on it the device type named, or by
//! default the iPhone Pro with the highest number.

use crate::code::{Code, Failure};
use serde_json::Value;

/// A runtime and a device type of it, by their identifiers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    /// The runtime, `com.apple.CoreSimulator.SimRuntime.iOS-…`.
    pub runtime: String,
    /// The device type, `com.apple.CoreSimulator.SimDeviceType.…`.
    pub device_type: String,
    /// The device type's name, `iPhone 18 Pro`.
    pub name: String,
}

fn version(v: &str) -> Vec<u64> {
    v.split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

/// The number of an `iPhone <n> Pro`, if that is what `name` is.
fn pro_number(name: &str) -> Option<u64> {
    name.strip_prefix("iPhone ")?
        .strip_suffix(" Pro")?
        .parse()
        .ok()
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// Picks from `runtimes`, the JSON `simctl list runtimes -j` printed; `want` is a device type's
/// name.
///
/// # Errors
/// `not_found` for no available iOS runtime or no such device type, `engine` for output that is
/// not that JSON.
pub fn pick(runtimes: &str, want: Option<&str>) -> Result<Pick, Failure> {
    let v: Value = serde_json::from_str(runtimes)
        .map_err(|e| Failure::new(Code::Engine, format!("simctl printed no runtimes: {e}")))?;
    let runtime = v
        .get("runtimes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|r| r.get("isAvailable").and_then(Value::as_bool) == Some(true))
        .filter(|r| text(r, "platform") == "iOS" || text(r, "identifier").contains(".iOS-"))
        .max_by_key(|r| version(text(r, "version")))
        .ok_or_else(|| {
            Failure::new(
                Code::NotFound,
                "no iOS in Xcode: `twin setup ios` brings it",
            )
        })?;
    let types: Vec<&Value> = runtime
        .get("supportedDeviceTypes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .collect();
    let chosen = match want {
        Some(w) => types.iter().find(|t| text(t, "name") == w),
        None => types
            .iter()
            .filter_map(|t| pro_number(text(t, "name")).map(|n| (n, t)))
            .max_by_key(|(n, _)| *n)
            .map(|(_, t)| t),
    };
    let t = chosen.ok_or_else(|| {
        Failure::new(
            Code::NotFound,
            format!(
                "iOS {} has no device type {}",
                text(runtime, "version"),
                want.unwrap_or("iPhone <n> Pro")
            ),
        )
    })?;
    Ok(Pick {
        runtime: text(runtime, "identifier").to_owned(),
        device_type: text(t, "identifier").to_owned(),
        name: text(t, "name").to_owned(),
    })
}

/// `8.46 GB` or `512 bytes` as bytes.
fn amount(number: &str, unit: &str) -> Option<u64> {
    let scale: u64 = match unit.trim_matches(|c: char| !c.is_ascii_alphabetic()) {
        "bytes" | "byte" => 1,
        "KB" => 1_000,
        "MB" => 1_000_000,
        "GB" => 1_000_000_000,
        _ => return None,
    };
    let number = number.trim_start_matches('(').replace(',', ".");
    let (whole, part) = number.split_once('.').unwrap_or((&number, ""));
    if part.len() > 9 {
        return None;
    }
    let tens = 10u64.checked_pow(u32::try_from(part.len()).ok()?)?;
    let part: u64 = if part.is_empty() {
        0
    } else {
        part.parse().ok()?
    };
    let whole: u64 = if whole == "Zero" {
        0
    } else {
        whole.parse().ok()?
    };
    whole
        .checked_mul(scale)?
        .checked_add(part.checked_mul(scale)? / tens)
}

/// The bytes here and in all, where a line of `xcodebuild -downloadPlatform iOS` tells them:
/// `Downloading iOS 27.0 Simulator (24A434): 12.3% (1.04 GB of 8.46 GB)`.
#[must_use]
pub fn downloaded(line: &str) -> Option<(u64, u64)> {
    let words: Vec<&str> = line.split_whitespace().collect();
    words.windows(5).find_map(|w| match w {
        [have, of_have, "of", all, of_all] => {
            let size = amount(all, of_all).filter(|n| *n > 0)?;
            Some((amount(have, of_have)?.min(size), size))
        }
        _ => None,
    })
}

#[cfg(test)]
#[path = "sim_catalog_tests.rs"]
mod tests;
