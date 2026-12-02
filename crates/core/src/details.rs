//! Everything known about one twin, laid out (docs/CONTRACT.md T40): its record and state, and for
//! a machine of this Mac its size, disk, network, process, age and whether its guest is up. The
//! adapters gather the facts (files, the process table, the runner, the host's DHCP leases); the
//! core only shapes them: the JSON `list` and `show` give, a row of `twin list`, the card of
//! `twin show`. Times are seconds since the Unix epoch, handed in, as the core reads no clock.

use crate::record::Record;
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

/// `twin list`'s table: a header, then a row a twin, columns aligned; `-` where a fact is unknown.
#[must_use]
pub fn table(all: &[Details], now: u64) -> String {
    let head = [
        "NAME", "STATE", "ENGINE", "OS", "IMAGE", "CPUS", "MEMORY", "DISK", "IP", "UP",
    ];
    let mut rows = vec![head.map(str::to_owned).to_vec()];
    for d in all {
        let m = d.machine.as_ref();
        let or = |v: Option<String>| v.unwrap_or_else(|| "-".into());
        rows.push(vec![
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
        ]);
    }
    let widths: Vec<usize> = (0..head.len())
        .map(|c| {
            rows.iter()
                .map(|r| r.get(c).map_or(0, |s| s.chars().count()))
                .max()
                .unwrap_or(0)
        })
        .collect();
    rows.iter()
        .map(|r| {
            r.iter()
                .zip(&widths)
                .map(|(s, w)| format!("{s:<w$}"))
                .collect::<Vec<_>>()
                .join("  ")
                .trim_end()
                .to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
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

/// `8 GiB`, `4.5 GiB`, `512 MiB`.
fn mib(m: u64) -> String {
    if m >= 1024 {
        gib(m * 1024 * 1024)
    } else {
        format!("{m} MiB")
    }
}

/// `21.3 GiB`, `640 MiB`.
fn bytes(b: u64) -> String {
    if b >= 1 << 30 {
        gib(b)
    } else {
        format!("{} MiB", b >> 20)
    }
}

fn gib(b: u64) -> String {
    let tenths = (b * 10 + (1 << 29)) >> 30;
    if tenths.is_multiple_of(10) {
        format!("{} GiB", tenths / 10)
    } else {
        format!("{}.{} GiB", tenths / 10, tenths % 10)
    }
}

/// `45s`, `12m 03s`, `2h 05m`, `3d 4h`.
fn span(s: u64) -> String {
    match s {
        0..60 => format!("{s}s"),
        60..3600 => format!("{}m {:02}s", s / 60, s % 60),
        3600..86_400 => format!("{}h {:02}m", s / 3600, s % 3600 / 60),
        _ => format!("{}d {}h", s / 86_400, s % 86_400 / 3600),
    }
}

/// `2026-12-02 14:05 UTC` from seconds since the epoch.
fn date(t: u64) -> String {
    let (days, rest) = (t / 86_400, t % 86_400);
    // Days to a civil date, after Howard Hinnant's algorithm.
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + u64::from(m <= 2);
    format!(
        "{y}-{m:02}-{d:02} {:02}:{:02} UTC",
        rest / 3600,
        rest % 3600 / 60
    )
}

#[cfg(test)]
#[path = "details_tests.rs"]
mod tests;
