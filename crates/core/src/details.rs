//! Everything known about one twin, laid out (docs/CONTRACT.md T40): its record and state, and for
//! a machine of this Mac its size, disk, network, process, age and whether its guest is up. The
//! adapters gather the facts (files, the process table, the runner, the host's DHCP leases); the
//! core only shapes them: the JSON `list` and `show` give, a row of `twin list`, the card of
//! `twin show`. Times are seconds since the Unix epoch, handed in, as the core reads no clock.

use crate::record::Record;
use crate::units::{bytes, date, mib, span};
use serde_json::{Map, Value, json};

/// A disk image: what it may grow to and the blocks the host gives it. A copy-on-write clone
/// shares its blocks with its image until it writes them, so `allocated` counts the shared ones
/// too: it is an upper bound on the space the twin takes, never its own share.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Disk {
    /// Its size, in bytes.
    pub size: u64,
    /// The bytes allocated to it on the host, shared ones included.
    pub allocated: u64,
}

/// A machine of this Mac. Every field the engine could not learn stays empty.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Machine {
    /// The image it was cloned from.
    pub image: Option<String>,
    /// When it was made.
    pub created: Option<u64>,
    /// Its processors.
    pub cpus: u32,
    /// Its memory, in MiB.
    pub memory_mib: u64,
    /// Its display: width, height, pixels per inch.
    pub display: Option<(u32, u32, u32)>,
    /// Its disk.
    pub disk: Option<Disk>,
    /// Its network card's address.
    pub mac: Option<String>,
    /// Its address on the host's network, while it runs.
    pub ip: Option<String>,
    /// The runner's process, while it runs.
    pub pid: Option<i32>,
    /// When it started, while it runs.
    pub started: Option<u64>,
    /// Whether its guest has said it is up, while it runs.
    pub ready: Option<bool>,
    /// Whether it can be suspended, while it runs.
    pub suspendable: Option<bool>,
    /// Whether a saved state waits to be resumed.
    pub saved: bool,
}

/// One twin as `list` and `show` give it.
#[derive(Clone, Debug)]
pub struct Details {
    /// Its record.
    pub record: Record,
    /// Its state, as the contract spells it.
    pub state: &'static str,
    /// The machine, when its engine runs one on this Mac.
    pub machine: Option<Machine>,
}

/// A twin whose record cannot be read, so nothing but its folder's name and the reason is known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken {
    /// Its folder's name.
    pub name: String,
    /// Why the record cannot be read.
    pub why: String,
}

impl Broken {
    /// The JSON `list` gives in its place: `name`, `state` `unknown` and `error`.
    #[must_use]
    pub fn to_json(&self) -> Value {
        json!({ "name": self.name, "state": "unknown", "error": self.why })
    }
}

/// One row of `twin list`.
pub type Row = Result<Details, Broken>;

/// The JSON array `list` gives.
#[must_use]
pub fn list_json(all: &[Row], now: u64) -> Value {
    all.iter()
        .map(|row| match row {
            Ok(d) => d.to_json(now),
            Err(broken) => broken.to_json(),
        })
        .collect()
}

impl Details {
    /// The JSON both commands give: the record, `state`, and `machine` when there is one.
    #[must_use]
    pub fn to_json(&self, now: u64) -> Value {
        let mut v = self.record.to_json();
        if let Value::Object(m) = &mut v {
            m.insert("state".into(), json!(self.state));
            if let Some(machine) = &self.machine {
                m.insert("machine".into(), machine_json(machine, now));
            }
        }
        v
    }

    /// The card `twin show` prints: one fact a line.
    #[must_use]
    pub fn card(&self, now: u64) -> String {
        let r = &self.record;
        let mut lines = vec![format!(
            "{}  {} · {} · {}",
            r.name,
            r.engine.as_str(),
            r.os.as_str(),
            state_text(self)
        )];
        let mut fact = |k: &str, v: String| lines.push(format!("{k:<9} {v}"));
        if let Some(m) = &self.machine {
            let made = m.created.map(|t| format!(", made {}", date(t)));
            fact(
                "image",
                format!(
                    "{}{}",
                    m.image.as_deref().unwrap_or("-"),
                    made.unwrap_or_default()
                ),
            );
            let shown = m
                .display
                .map(|(w, h, ppi)| format!(", display {w}x{h} at {ppi} ppi"))
                .unwrap_or_default();
            fact(
                "machine",
                format!("{} cpus, {}{shown}", m.cpus, mib(m.memory_mib)),
            );
            if let Some(d) = m.disk {
                fact(
                    "disk",
                    format!("{}, {} allocated", bytes(d.size), bytes(d.allocated)),
                );
            }
            let net = [m.mac.clone(), m.ip.clone()]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>();
            if !net.is_empty() {
                fact("network", net.join(", "));
            }
            if let Some(pid) = m.pid {
                let up = m
                    .started
                    .map(|s| format!(", up {}", span(now.saturating_sub(s))));
                let susp = if m.suspendable == Some(true) {
                    ", can suspend"
                } else {
                    ""
                };
                fact(
                    "process",
                    format!("pid {pid}{}{susp}", up.unwrap_or_default()),
                );
            }
            if m.saved {
                fact("saved", "a saved state; the next up resumes it".into());
            }
        }
        fact("screen", r.screen.as_str().to_owned());
        if let Some(a) = &r.agent {
            fact("agent", a.to_text());
        }
        lines.join("\n")
    }
}

fn state_text(d: &Details) -> String {
    match d.machine.as_ref().and_then(|m| m.ready) {
        Some(true) => format!("{}, ready", d.state),
        Some(false) => format!("{}, booting", d.state),
        None => d.state.to_owned(),
    }
}

fn machine_json(m: &Machine, now: u64) -> Value {
    let mut o = Map::new();
    let mut put = |k: &str, v: Value| {
        if !v.is_null() {
            o.insert(k.into(), v);
        }
    };
    put("image", json!(m.image));
    put("createdAt", json!(m.created));
    put("cpus", json!(m.cpus));
    put("memoryMib", json!(m.memory_mib));
    put(
        "display",
        json!(
            m.display
                .map(|(w, h, ppi)| json!({ "width": w, "height": h, "ppi": ppi }))
        ),
    );
    put(
        "disk",
        json!(
            m.disk
                .map(|d| json!({ "sizeBytes": d.size, "allocatedBytes": d.allocated }))
        ),
    );
    put("mac", json!(m.mac));
    put("ip", json!(m.ip));
    put("pid", json!(m.pid));
    put("startedAt", json!(m.started));
    put("uptimeS", json!(m.started.map(|s| now.saturating_sub(s))));
    put("ready", json!(m.ready));
    put("suspendable", json!(m.suspendable));
    put("saved", json!(m.saved));
    Value::Object(o)
}

/// `twin list`'s table: a header, then a row a twin, columns aligned; `-` where a fact is unknown,
/// and after the row of a twin that cannot be read, the reason.
#[must_use]
pub fn table(all: &[Row], now: u64) -> String {
    let head = [
        "NAME", "STATE", "ENGINE", "OS", "IMAGE", "CPUS", "MEMORY", "DISK", "IP", "UP",
    ];
    let mut rows = vec![head.map(str::to_owned).to_vec()];
    for row in all {
        rows.push(match row {
            Ok(d) => cells(d, now),
            Err(broken) => {
                let mut row = vec![broken.name.clone(), "unknown".into()];
                row.resize(head.len(), "-".into());
                row
            }
        });
    }
    let widths: Vec<usize> = (0..head.len())
        .map(|c| {
            rows.iter()
                .map(|r| r.get(c).map_or(0, |s| s.chars().count()))
                .max()
                .unwrap_or(0)
        })
        .collect();
    let why = std::iter::once(None).chain(all.iter().map(|row| row.as_ref().err()));
    rows.iter()
        .zip(why)
        .map(|(r, broken)| {
            let line = r
                .iter()
                .zip(&widths)
                .map(|(s, w)| format!("{s:<w$}"))
                .collect::<Vec<_>>()
                .join("  ");
            match broken {
                Some(b) => format!("{line}  {}", b.why),
                None => line.trim_end().to_owned(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The cells of a twin's row, in the table's order.
fn cells(d: &Details, now: u64) -> Vec<String> {
    let m = d.machine.as_ref();
    let or = |v: Option<String>| v.unwrap_or_else(|| "-".into());
    vec![
        d.record.name.to_string(),
        state_text(d),
        d.record.engine.as_str().to_owned(),
        d.record.os.as_str().to_owned(),
        or(m.and_then(|m| m.image.clone())),
        or(m.map(|m| m.cpus.to_string())),
        or(m.map(|m| mib(m.memory_mib))),
        or(m.and_then(|m| m.disk).map(|d| bytes(d.size))),
        or(m.and_then(|m| m.ip.clone())),
        or(m.and_then(|m| m.started)
            .map(|s| span(now.saturating_sub(s)))),
    ]
}

/// The address the host's DHCP server gave the card `mac`, from the text of its leases file
/// (macOS writes octets without their leading zero there).
#[must_use]
pub fn lease_ip(leases: &str, mac: &str) -> Option<String> {
    let want: Vec<String> = mac
        .split(':')
        .map(|o| o.trim_start_matches('0').to_lowercase())
        .map(|o| if o.is_empty() { "0".into() } else { o })
        .collect();
    let want = want.join(":");
    let mut ip = None;
    for line in leases.lines().map(str::trim) {
        if line == "{" {
            ip = None;
        } else if let Some(a) = line.strip_prefix("ip_address=") {
            ip = Some(a.to_owned());
        } else if let Some(hw) = line.strip_prefix("hw_address=")
            && hw.split_once(',').map(|(_, m)| m.to_lowercase()).as_deref() == Some(want.as_str())
        {
            return ip;
        }
    }
    None
}

#[cfg(test)]
#[path = "details_tests.rs"]
mod tests;
