//! vsock sockets as std streams, for hosts and guests (macOS and Linux).
//!
//! A [`Listener`] binds a port on any context id; each accepted connection is a `UnixStream`,
//! which reads and writes any connected socket. Every `unsafe` block is one socket call on values
//! this module owns.

use std::io;
use std::mem::size_of;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::net::UnixStream;

/// A vsock socket listening on one port.
#[derive(Debug)]
pub struct Listener {
    fd: OwnedFd,
    port: u32,
}

fn address(cid: u32, port: u32) -> libc::sockaddr_vm {
    // SAFETY: sockaddr_vm is plain old data; all zero is a valid value before the fields are set.
    let mut a: libc::sockaddr_vm = unsafe { std::mem::zeroed() };
    #[cfg(target_os = "macos")]
    {
        a.svm_len = u8::try_from(size_of::<libc::sockaddr_vm>()).unwrap_or(u8::MAX);
    }
    a.svm_family = libc::sa_family_t::try_from(libc::AF_VSOCK).unwrap_or_default();
    a.svm_cid = cid;
    a.svm_port = port;
    a
}

fn check(r: libc::c_int) -> io::Result<libc::c_int> {
    if r < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(r)
    }
}

fn socket() -> io::Result<OwnedFd> {
    // SAFETY: socket(2) takes no pointers; a non-negative result is a new descriptor we own.
    let fd = check(unsafe { libc::socket(libc::AF_VSOCK, libc::SOCK_STREAM, 0) })?;
    // SAFETY: `fd` was just returned by socket(2) and is owned by nobody else.
    private(unsafe { OwnedFd::from_raw_fd(fd) })
}

/// Keeps a socket out of the programs this process starts (std does so for its own sockets): one
/// left running would hold the port, and an agent started again could not listen (T53).
fn private(fd: OwnedFd) -> io::Result<OwnedFd> {
    // SAFETY: fcntl(2) on a descriptor we own; no pointers.
    check(unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) })?;
    Ok(fd)
}

fn socklen() -> libc::socklen_t {
    libc::socklen_t::try_from(size_of::<libc::sockaddr_vm>()).unwrap_or(libc::socklen_t::MAX)
}

impl Listener {
    /// Listens on `port` for connections from any context (the host, in a guest).
    ///
    /// # Errors
    /// The OS's, as when vsock is not available here or the port is taken.
    pub fn bind(port: u32) -> io::Result<Self> {
        let fd = socket()?;
        let a = address(libc::VMADDR_CID_ANY, port);
        // SAFETY: `a` is a valid sockaddr_vm and the length passed is its size.
        check(unsafe {
            libc::bind(
                fd.as_raw_fd(),
                (&raw const a).cast::<libc::sockaddr>(),
                socklen(),
            )
        })?;
        // SAFETY: listen(2) on a descriptor we own; no pointers.
        check(unsafe { libc::listen(fd.as_raw_fd(), 64) })?;
        Ok(Self { fd, port })
    }

    /// The port listened on.
    #[must_use]
    pub const fn port(&self) -> u32 {
        self.port
    }

    /// Waits for the next connection.
    ///
    /// # Errors
    /// The OS's.
    pub fn accept(&self) -> io::Result<UnixStream> {
        loop {
            // SAFETY: accept(2) with null address arguments, which it allows.
            let r = unsafe {
                libc::accept(
                    self.fd.as_raw_fd(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            match check(r) {
                Ok(fd) => {
                    // SAFETY: a non-negative result of accept(2) is a new descriptor we own.
                    return private(unsafe { OwnedFd::from_raw_fd(fd) }).map(UnixStream::from);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
    }
}

/// Connects to `port` of context `cid` (2 is the host, from a guest).
///
/// # Errors
/// The OS's.
pub fn connect(cid: u32, port: u32) -> io::Result<UnixStream> {
    let fd = socket()?;
    let a = address(cid, port);
    // SAFETY: `a` is a valid sockaddr_vm and the length passed is its size.
    check(unsafe {
        libc::connect(
            fd.as_raw_fd(),
            (&raw const a).cast::<libc::sockaddr>(),
            socklen(),
        )
    })?;
    Ok(UnixStream::from(fd))
}

#[cfg(test)]
#[path = "vsock_tests.rs"]
mod tests;
