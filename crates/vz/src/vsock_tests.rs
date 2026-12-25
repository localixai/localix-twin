//! What the programs a listener's process starts are handed. A Mac has no vsock outside a
//! virtual machine, so the mark is checked on a descriptor of another kind; the guest's sockets
//! all pass through it.
use super::private;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

#[test]
fn a_descriptor_is_kept_out_of_the_programs_started() {
    // SAFETY: dup(2) of standard error: a new descriptor, without the close-on-exec mark.
    let fd = unsafe { libc::dup(2) };
    assert!(fd >= 0);
    // SAFETY: `fd` was just returned by dup(2) and is owned by nobody else.
    let fd = private(unsafe { OwnedFd::from_raw_fd(fd) }).expect("marked");
    // SAFETY: fcntl(2) reading the flags of a descriptor we own.
    let flags = unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_GETFD) };
    assert_eq!(flags & libc::FD_CLOEXEC, libc::FD_CLOEXEC);
}
