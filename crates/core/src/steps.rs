//! The steps `twin do` runs in one screen session (docs/CONTRACT.md T48), read strictly from JSON
//! before anything runs: each step is one action with the options that action takes, and a step
//! with no known action, two, or an option it does not take, beside it or inside it (`wait`,
//! `screenshot`), is `usage`, naming the step.

use crate::code::Failure;
use crate::pointer::Button;
use serde_json::{Map, Value};

/// What a step does.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Move the pointer.
    Move {
        /// Where.
        at: (f64, f64),
    },
    /// Click.
    Click {
        /// Where.
        at: (f64, f64),
        /// Which button.
        button: Button,
        /// Twice.
        double: bool,
    },
    /// Press, move, release.
    Drag {
        /// From.
        from: (f64, f64),
        /// To.
        to: (f64, f64),
    },
    /// Wheel notches.
    Scroll {
        /// Where.
        at: (f64, f64),
        /// Down (negative: up).
        dy: i32,
        /// Right (negative: left).
        dx: i32,
    },
    /// Type text.
    Type {
        /// The text.
        text: String,
        /// Characters a second, at once without.
        cps: Option<u32>,
    },
    /// A key or chord.
    Key {
        /// Its name.
        combo: String,
    },
    /// Wait for a still screen.
    Wait {
        /// Still for this long.
        idle_ms: u64,
        /// At most this long.
        timeout_ms: u64,
    },
    /// Do nothing for a while.
    Pause {
        /// How long.
        ms: u32,
    },
    /// A screenshot.
    Screenshot {
        /// Its longer side at most.
        max: Option<u32>,
        /// Where to write it.
        out: Option<String>,
    },
}

/// One step: its action and how its coordinates are read.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// What it does.
    pub action: Action,
    /// Glide there over this long (move, click, drag).
    pub glide_ms: Option<u32>,
    /// Coordinates are screen pixels, not the last screenshot's.
    pub screen_space: bool,
}

/// Each action's key and the options it takes beside `space`.
const ACTIONS: [(&str, &[&str]); 9] = [
    ("move", &["glide"]),
    ("click", &["glide", "button", "double"]),
    ("drag", &["glide"]),
    ("scroll", &["dx"]),
    ("type", &["cps"]),
    ("key", &[]),
    ("wait", &[]),
    ("pause", &[]),
    ("screenshot", &[]),
];

fn bad(i: usize, why: impl std::fmt::Display) -> Failure {
    Failure::usage(format!("step {i}: {why}"))
}

/// Reads a list of steps.
///
/// # Errors
/// `usage` for JSON that is not a list of steps, naming the first wrong step.
pub fn parse(text: &str) -> Result<Vec<Step>, Failure> {
    let v: Value = serde_json::from_str(text)
        .map_err(|e| Failure::usage(format!("the steps are not JSON: {e}")))?;
    let list = v
        .as_array()
        .ok_or_else(|| Failure::usage("the steps are a JSON list"))?;
    list.iter().enumerate().map(|(i, s)| step(i, s)).collect()
}

fn step(i: usize, v: &Value) -> Result<Step, Failure> {
    let o = v.as_object().ok_or_else(|| bad(i, "a step is an object"))?;
    let found: Vec<&(&str, &[&str])> = ACTIONS.iter().filter(|(k, _)| o.contains_key(*k)).collect();
    let [(key, options)] = found.as_slice() else {
        return Err(bad(
            i,
            "a step has one action of: move, click, drag, scroll, type, key, wait, pause, screenshot",
        ));
    };
    if let Some(extra) = o
        .keys()
        .find(|k| k.as_str() != *key && k.as_str() != "space" && !options.contains(&k.as_str()))
    {
        return Err(bad(i, format!("`{key}` takes no `{extra}`")));
    }
    let screen_space = match o.get("space").map(Value::as_str) {
        None | Some(Some("shot")) => false,
        Some(Some("screen")) => true,
        Some(_) => return Err(bad(i, "space: shot or screen")),
    };
    let glide_ms = opt_u32(i, o, "glide")?;
    let action = action(i, key, o)?;
    Ok(Step {
        action,
        glide_ms,
        screen_space,
    })
}

fn action(i: usize, key: &str, o: &Map<String, Value>) -> Result<Action, Failure> {
    let v = o.get(key).unwrap_or(&Value::Null);
    Ok(match key {
        "move" => {
            let [x, y] = numbers(i, v)?;
            Action::Move { at: (x, y) }
        }
        "click" => {
            let [x, y] = numbers(i, v)?;
            Action::Click {
                at: (x, y),
                button: button(i, o)?,
                double: flag(i, o, "double")?,
            }
        }
        "drag" => {
            let [x1, y1, x2, y2] = numbers(i, v)?;
            Action::Drag {
                from: (x1, y1),
                to: (x2, y2),
            }
        }
        "scroll" => {
            let [x, y, dy] = numbers(i, v)?;
            let dx = o.get("dx").map_or(Ok(0.0), |d| {
                d.as_f64().ok_or_else(|| bad(i, "dx: a whole number"))
            })?;
            Action::Scroll {
                at: (x, y),
                dy: notches(i, dy)?,
                dx: notches(i, dx)?,
            }
        }
        "type" => Action::Type {
            text: text(i, v, "type")?,
            cps: opt_u32(i, o, "cps")?,
        },
        "key" => Action::Key {
            combo: text(i, v, "key")?,
        },
        "wait" => {
            let w = inside(i, v, key, &["idle", "timeout"])?;
            Action::Wait {
                idle_ms: opt_u32(i, w, "idle")?.map_or(500, u64::from),
                timeout_ms: opt_u32(i, w, "timeout")?.map_or(10_000, u64::from),
            }
        }
        "pause" => Action::Pause {
            ms: v
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| bad(i, "pause: milliseconds"))?,
        },
        _ => {
            let s = inside(i, v, key, &["max", "o"])?;
            let out = s.get("o").map(|p| text(i, p, "o")).transpose()?;
            Action::Screenshot {
                max: opt_u32(i, s, "max")?,
                out,
            }
        }
    })
}

/// The options given inside action `key`, which takes only `options` there.
fn inside<'a>(
    i: usize,
    v: &'a Value,
    key: &str,
    options: &[&str],
) -> Result<&'a Map<String, Value>, Failure> {
    let o = v
        .as_object()
        .ok_or_else(|| bad(i, format!("{key}: an object, {{}} for the defaults")))?;
    match o.keys().find(|k| !options.contains(&k.as_str())) {
        Some(extra) => Err(bad(i, format!("`{key}` takes no `{extra}`"))),
        None => Ok(o),
    }
}

fn button(i: usize, o: &Map<String, Value>) -> Result<Button, Failure> {
    match o.get("button") {
        None => Ok(Button::Left),
        Some(b) => b
            .as_str()
            .and_then(Button::parse)
            .ok_or_else(|| bad(i, "button: left, right or middle")),
    }
}

fn flag(i: usize, o: &Map<String, Value>, key: &str) -> Result<bool, Failure> {
    o.get(key).map_or(Ok(false), |d| {
        d.as_bool()
            .ok_or_else(|| bad(i, format!("{key}: true or false")))
    })
}

fn text(i: usize, v: &Value, key: &str) -> Result<String, Failure> {
    v.as_str()
        .map(str::to_owned)
        .ok_or_else(|| bad(i, format!("{key}: a string")))
}

fn numbers<const N: usize>(i: usize, v: &Value) -> Result<[f64; N], Failure> {
    let want = || bad(i, format!("{N} numbers"));
    let list: Vec<f64> = v
        .as_array()
        .ok_or_else(want)?
        .iter()
        .map(|x| x.as_f64().ok_or_else(want))
        .collect::<Result<_, _>>()?;
    list.try_into().map_err(|_wrong_length: Vec<f64>| want())
}

fn notches(i: usize, f: f64) -> Result<i32, Failure> {
    if f.fract() != 0.0 || f.abs() > 1_000.0 {
        return Err(bad(i, "a whole number of notches, at most 1000"));
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a whole number at most 1000 in size"
    )]
    let n = f as i32;
    Ok(n)
}

fn opt_u32(i: usize, o: &Map<String, Value>, key: &str) -> Result<Option<u32>, Failure> {
    o.get(key)
        .map(|v| {
            v.as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| bad(i, format!("{key}: a whole number")))
        })
        .transpose()
}

#[cfg(test)]
#[path = "steps_tests.rs"]
mod tests;
