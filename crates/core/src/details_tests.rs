//! Tests of `details`: the JSON, the table and the card of a twin, and the leases file.

use super::*;
use crate::name::TwinName;
use crate::record::{EngineKind, Os};
use crate::url::ScreenUrl;

const NOW: u64 = 1_796_220_000; // 2026-12-02 14:00 UTC

fn record(name: &str, engine: EngineKind) -> Record {
    Record {
        name: TwinName::parse(name).unwrap(),
        engine,
        os: Os::Macos,
        screen: ScreenUrl::parse("vnc://127.0.0.1:5900").unwrap(),
        agent: None,
    }
}

fn running() -> Details {
    Details {
        record: record("work", EngineKind::Vz),
        state: "running",
        machine: Some(Machine {
            image: Some("tahoe-dev".into()),
            created: Some(NOW - 86_400),
            cpus: 4,
            memory_mib: 8192,
            display: Some((1920, 1200, 144)),
            disk: Some(Disk {
                size: 80 << 30,
                allocated: 3 << 29,
            }),
            mac: Some("9e:b6:07:94:64:6e".into()),
            ip: Some("192.168.64.7".into()),
            pid: Some(4242),
            started: Some(NOW - 725),
            ready: Some(true),
            suspendable: Some(true),
            saved: false,
        }),
    }
}

#[test]
fn the_json_keeps_the_record_and_adds_the_machine() {
    let v = running().to_json(NOW);
    assert_eq!(v["name"], "work");
    assert_eq!(v["state"], "running");
    let m = &v["machine"];
    assert_eq!(m["image"], "tahoe-dev");
    assert_eq!(m["memoryMib"], 8192);
    assert_eq!(m["disk"]["allocatedBytes"], 3_u64 << 29);
    assert_eq!(m["uptimeS"], 725);
    assert_eq!(m["ready"], true);
    assert_eq!(m["display"]["ppi"], 144);
}

#[test]
fn a_stopped_machine_says_nothing_of_a_process() {
    let mut d = running();
    d.state = "stopped";
    if let Some(m) = &mut d.machine {
        (m.pid, m.started, m.ready, m.ip, m.suspendable) = (None, None, None, None, None);
    }
    let m = &d.to_json(NOW)["machine"];
    for k in ["pid", "startedAt", "uptimeS", "ready", "ip", "suspendable"] {
        assert!(m.get(k).is_none(), "{k} is present");
    }
    assert_eq!(m["saved"], false);
}

#[test]
fn an_attached_twin_has_no_machine() {
    let d = Details {
        record: record("far", EngineKind::Attach),
        state: "unknown",
        machine: None,
    };
    assert!(d.to_json(NOW).get("machine").is_none());
    let t = table(&[Ok(d)], NOW);
    assert!(
        t.lines()
            .nth(1)
            .unwrap()
            .starts_with("far   unknown  attach  macos  -")
    );
}

#[test]
fn the_table_aligns_its_columns() {
    let t = table(&[Ok(running())], NOW);
    let mut lines = t.lines();
    let head = lines.next().unwrap();
    let row = lines.next().unwrap();
    assert_eq!(head.find("STATE"), row.find("running"));
    assert_eq!(head.find("IP"), row.find("192.168.64.7"));
    assert!(row.contains("running, ready"));
    assert!(row.contains("8 GiB"));
    assert!(row.contains("80 GiB"));
    assert!(row.ends_with("12m 05s"));
}

#[test]
fn the_card_tells_each_fact_once() {
    let c = running().card(NOW);
    assert!(c.starts_with("work  vz · macos · running, ready"));
    assert!(c.contains("image     tahoe-dev, made 2026-12-01 14:00 UTC"));
    assert!(c.contains("machine   4 cpus, 8 GiB, display 1920x1200 at 144 ppi"));
    assert!(c.contains("disk      80 GiB, 1.5 GiB allocated"));
    assert!(c.contains("network   9e:b6:07:94:64:6e, 192.168.64.7"));
    assert!(c.contains("process   pid 4242, up 12m 05s, can suspend"));
}

#[test]
fn a_booting_machine_says_so() {
    let mut d = running();
    if let Some(m) = &mut d.machine {
        m.ready = Some(false);
    }
    assert!(d.card(NOW).contains("running, booting"));
}

#[test]
fn spans_and_sizes_read_well() {
    assert_eq!(span(45), "45s");
    assert_eq!(span(3725), "1h 02m");
    assert_eq!(span(3 * 86_400 + 4 * 3600), "3d 4h");
    assert_eq!(mib(512), "512 MiB");
    assert_eq!(mib(4608), "4.5 GiB");
    assert_eq!(bytes(640 << 20), "640 MiB");
    assert_eq!(date(0), "1970-01-01 00:00 UTC");
    assert_eq!(date(951_782_400), "2000-02-29 00:00 UTC");
}

const LEASES: &str = "{
\tname=work
\tip_address=192.168.64.7
\thw_address=1,9e:b6:7:94:64:6e
\tidentifier=1,9e:b6:7:94:64:6e
\tlease=0x692f1a2b
}
{
\tname=other
\tip_address=192.168.64.3
\thw_address=1,2:0:0:0:0:1
}
";

#[test]
fn a_lease_is_found_by_its_card_without_leading_zeros() {
    assert_eq!(
        lease_ip(LEASES, "9e:b6:07:94:64:6e").as_deref(),
        Some("192.168.64.7")
    );
    assert_eq!(
        lease_ip(LEASES, "02:00:00:00:00:01").as_deref(),
        Some("192.168.64.3")
    );
    assert_eq!(lease_ip(LEASES, "02:00:00:00:00:02"), None);
    assert_eq!(lease_ip("", "02:00:00:00:00:01"), None);
}
