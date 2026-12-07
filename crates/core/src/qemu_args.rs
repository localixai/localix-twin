//! The command line of a `qemu` twin's machine (docs/CONTRACT.md T59, T62-T64): one argv for
//! Windows Setup (the framebuffer screen, the install medium, the network closed to the outside)
//! and one for every later start (the virtio screen at the display's size, the network open, a
//! saved state loaded or none). Every value is a number, a fixed word or a checked path with its
//! commas doubled, so nothing becomes an option QEMU was not meant to read.

use crate::code::{Code, Failure};
use crate::qmp_wire::SavedState;

/// The guest's port the agent listens on (T64).
pub const AGENT_PORT: u16 = 7000;
/// The address and port the guest announces itself to, handed to the runner (T64).
pub const ANNOUNCE: &str = "10.0.2.100:7001";
/// The first VNC port; QEMU numbers displays from it.
const VNC_BASE: u16 = 5900;

/// What the machine is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Machine {
    /// Virtual CPUs.
    pub cpus: u32,
    /// Memory in MiB.
    pub memory_mib: u64,
    /// The display in pixels, width and height.
    pub display: (u32, u32),
    /// The network card's MAC: a clone keeps its image's, so the saved state loads into it.
    pub mac: String,
}

/// The files and sockets the machine uses, absolute paths on this Mac.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paths {
    /// The Arm firmware QEMU ships, read-only.
    pub firmware: String,
    /// The twin's firmware variables.
    pub vars: String,
    /// The twin's disk.
    pub disk: String,
    /// The QMP socket.
    pub qmp: String,
    /// The runner's socket the guest's announcement is handed to.
    pub ready: String,
}

/// The ports of this Mac's loopback the machine answers on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ports {
    display: u16,
    agent: u16,
}

impl Ports {
    /// The screen's VNC port and the port forwarded to the agent.
    ///
    /// # Errors
    /// `engine` for a VNC port below 5900 or an agent port of 0.
    pub fn new(vnc: u16, agent: u16) -> Result<Self, Failure> {
        match vnc.checked_sub(VNC_BASE) {
            Some(display) if agent != 0 => Ok(Self { display, agent }),
            _ => Err(Failure::new(
                Code::Engine,
                format!("ports: VNC {vnc} (5900 up) and agent {agent} (not 0)"),
            )),
        }
    }
}

/// How the machine starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Start {
    /// From its disk.
    Cold,
    /// From a state saved inside its disk.
    Saved(SavedState),
}

/// What the machine is started for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Windows Setup, from the install medium at this path (T59, T60).
    Setup {
        /// The medium's disk image.
        medium: String,
    },
    /// Any later start: `image prepare`, `up`.
    Run(Start),
}

/// The arguments after `qemu-system-aarch64`.
///
/// # Errors
/// `engine` for a path that is not absolute or holds a control character, a machine with no CPU,
/// no memory or no display, or a MAC that is not six hex pairs.
pub fn argv(m: &Machine, p: &Paths, ports: &Ports, phase: &Phase) -> Result<Vec<String>, Failure> {
    let path = |what: &str, v: &str| checked(what, v);
    if m.cpus == 0 || m.memory_mib == 0 || m.display.0 == 0 || m.display.1 == 0 {
        return Err(Failure::new(
            Code::Engine,
            "a machine needs CPUs, memory and a display",
        ));
    }
    if !mac(&m.mac) {
        return Err(Failure::new(Code::Engine, format!("MAC {:?}", m.mac)));
    }
    let mut a = head(m);
    let mut put = |pair: [&str; 2]| a.extend(pair.map(str::to_owned));
    put([
        "-drive",
        &format!(
            "if=pflash,format=raw,unit=0,readonly=on,file={}",
            path("firmware", &p.firmware)?
        ),
    ]);
    put([
        "-drive",
        &format!(
            "if=pflash,format=raw,unit=1,file={}",
            path("vars", &p.vars)?
        ),
    ]);
    put([
        "-drive",
        &format!(
            "if=none,id=disk,format=qcow2,discard=unmap,detect-zeroes=unmap,file={}",
            path("disk", &p.disk)?
        ),
    ]);
    put(["-device", "virtio-blk-pci,drive=disk,bootindex=0"]);
    put(["-device", "qemu-xhci,id=usb"]);
    put(["-device", "usb-kbd,bus=usb.0"]);
    put(["-device", "usb-tablet,bus=usb.0"]);
    let restrict = match phase {
        Phase::Setup { medium } => {
            put(["-device", "ramfb"]);
            put([
                "-drive",
                &format!(
                    "if=none,id=medium,format=raw,readonly=on,file={}",
                    path("medium", medium)?
                ),
            ]);
            put([
                "-device",
                "usb-storage,bus=usb.0,drive=medium,removable=on,bootindex=1",
            ]);
            "on"
        }
        Phase::Run(_) => {
            put([
                "-device",
                &format!("virtio-gpu-pci,xres={},yres={}", m.display.0, m.display.1),
            ]);
            "off"
        }
    };
    put([
        "-chardev",
        &format!("socket,id=ready,path={}", path("ready", &p.ready)?),
    ]);
    put([
        "-netdev",
        &format!(
            "user,id=net,restrict={restrict},hostfwd=tcp:127.0.0.1:{}-:{AGENT_PORT},guestfwd=tcp:{ANNOUNCE}-chardev:ready",
            ports.agent
        ),
    ]);
    put([
        "-device",
        &format!("virtio-net-pci,netdev=net,mac={}", m.mac),
    ]);
    put(["-rtc", "base=localtime"]);
    put([
        "-qmp",
        &format!("unix:{},server=on,wait=off", path("qmp", &p.qmp)?),
    ]);
    put(["-vnc", &format!("127.0.0.1:{},password=on", ports.display)]);
    if let Phase::Run(Start::Saved(state)) = phase {
        put(["-loadvm", state.as_str()]);
    }
    Ok(a)
}

/// The machine itself: Apple's hypervisor, the host's CPU, no default devices.
fn head(m: &Machine) -> Vec<String> {
    let cpus = m.cpus.to_string();
    let memory = format!("{}M", m.memory_mib);
    [
        "-nodefaults",
        "-machine",
        "virt,highmem=on,gic-version=3",
        "-accel",
        "hvf",
        "-cpu",
        "host",
    ]
    .into_iter()
    .chain(["-smp", &cpus, "-m", &memory])
    .map(str::to_owned)
    .collect()
}

/// An absolute path with no control character, its commas doubled for QEMU's option syntax.
fn checked(what: &str, v: &str) -> Result<String, Failure> {
    if v.starts_with('/') && !v.chars().any(char::is_control) {
        Ok(v.replace(',', ",,"))
    } else {
        Err(Failure::new(
            Code::Engine,
            format!("{what} path {v:?} is not absolute"),
        ))
    }
}

/// Six pairs of hex digits joined by `:`.
fn mac(v: &str) -> bool {
    let parts: Vec<&str> = v.split(':').collect();
    parts.len() == 6
        && parts
            .iter()
            .all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(test)]
#[path = "qemu_args_tests.rs"]
mod tests;
