//! What can be learned about a machine of this Mac (`vz`, `qemu`) without disturbing it (docs/CONTRACT.md T40):
//! its bundle, the disk's size and its blocks on the host, its origin and age from the files, the
//! runner's process and start from `run.json`, whether the guest is up from the runner's control
//! socket (a wait of no time), and its address from the leases of the host's DHCP server.

use crate::clock;
use crate::vm_store::{self, DISK, ORIGIN, RUN_JSON, STATE};
use crate::vz_ready;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::Duration;
use twin_core::details::{Disk, Machine, lease_ip};

/// Where macOS's DHCP server for virtual machines keeps its leases.
const LEASES: &str = "/var/db/dhcpd_leases";

/// The machine in `vm`, the bundle of the twin in `twin`; every fact that cannot be read stays
/// empty, so a half-made twin still lists.
#[must_use]
pub fn machine(twin: &Path, vm: &Path) -> Machine {
    machine_in(twin, vm, DISK, vm.join(STATE).is_file())
}

/// The machine in `vm`, its disk the file `disk` there, `saved` when a state waits; the facts of
/// every engine that runs machines on this Mac (T40).
#[must_use]
pub fn machine_in(twin: &Path, vm: &Path, disk: &str, saved: bool) -> Machine {
    let mut m = Machine {
        created: created(&twin.join("twin.json")),
        image: std::fs::read_to_string(vm.join(ORIGIN))
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty()),
        saved,
        ..Machine::default()
    };
    if let Ok(b) = vm_store::read(vm) {
        m.cpus = b.cpus;
        m.memory_mib = b.memory_mib;
        m.display = Some((b.display.width, b.display.height, b.display.ppi));
        m.mac = Some(b.mac);
    }
    m.disk = std::fs::metadata(vm.join(disk)).ok().map(|d| Disk {
        size: d.len(),
        // st_blocks counts 512-byte units whatever the file system's block size.
        allocated: d.blocks().saturating_mul(512),
    });
    if let Some(run) = vm_store::running(vm) {
        m.pid = Some(run.pid);
        m.suspendable = Some(run.suspendable);
        m.started = std::fs::metadata(vm.join(RUN_JSON))
            .and_then(|f| f.modified())
            .ok()
            .map(clock::unix);
        m.ready = Some(vz_ready::wait(vm, Duration::ZERO).is_ok());
        m.ip = m.mac.as_deref().and_then(|mac| {
            std::fs::read_to_string(LEASES)
                .ok()
                .and_then(|l| lease_ip(&l, mac))
        });
    }
    m
}

fn created(p: &Path) -> Option<u64> {
    let f = std::fs::metadata(p).ok()?;
    f.created().or_else(|_| f.modified()).ok().map(clock::unix)
}
