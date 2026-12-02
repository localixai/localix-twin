//! The framework's own VNC server (`_VZVNCServer`, a private class: there is no public way to see
//! a headless machine's screen). It serves the machine's display and takes its keyboard and
//! pointer, with VNC authentication. Signatures read from the runtime on macOS 26:
//! `initWithPort:(uint16_t)queue:securityConfiguration:`. The caller picks the port (one it found
//! free), so the URL is known at once and nothing waits for the server to choose.
//!
//! A client that does not announce the cursor pseudo-encoding (-239) makes this server stop the
//! whole machine: clients must always send it.

use crate::VzError;
use crate::objc::string;
use dispatch2::{DispatchQueue, DispatchRetained};
use objc2::msg_send;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject};
use objc2_virtualization::VZVirtualMachine;

/// A running VNC server of one machine.
pub(crate) struct Vnc {
    server: Retained<AnyObject>,
    _queue: DispatchRetained<DispatchQueue>,
}

fn class(name: &std::ffi::CStr) -> Result<&'static AnyClass, VzError> {
    AnyClass::get(name).ok_or_else(|| {
        VzError::new(format!(
            "this macOS has no {}: its Virtualization framework serves no VNC screen",
            name.to_string_lossy()
        ))
    })
}

impl Vnc {
    /// Starts serving `vm`'s screen on `port` of 127.0.0.1, guarded by `password`. Call on the
    /// machine's queue.
    pub(crate) fn start(vm: &VZVirtualMachine, port: u16, password: &str) -> Result<Self, VzError> {
        let security = class(c"_VZVNCAuthenticationSecurityConfiguration")?;
        let server_class = class(c"_VZVNCServer")?;
        let queue = DispatchQueue::new("ai.localix.vm.vnc", None);
        let pw = string(password);
        // SAFETY: the selectors and argument types are the ones the runtime reports for these
        // classes; every object passed is alive for the call.
        let server: Retained<AnyObject> = unsafe {
            let a: Allocated<AnyObject> = msg_send![security, alloc];
            let sec: Option<Retained<AnyObject>> = msg_send![a, initWithPassword: &*pw];
            let sec = sec.ok_or_else(|| VzError::new("the VNC security configuration failed"))?;
            let a: Allocated<AnyObject> = msg_send![server_class, alloc];
            let s: Option<Retained<AnyObject>> =
                msg_send![a, initWithPort: port, queue: &*queue, securityConfiguration: &*sec];
            let s = s.ok_or_else(|| VzError::new("the VNC server could not be made"))?;
            let _: () = msg_send![&*s, setVirtualMachine: vm];
            let _: () = msg_send![&*s, start];
            s
        };
        Ok(Self {
            server,
            _queue: queue,
        })
    }
}

impl Drop for Vnc {
    fn drop(&mut self) {
        // SAFETY: `stop` takes no arguments.
        unsafe {
            let _: () = msg_send![&*self.server, stop];
        }
    }
}
