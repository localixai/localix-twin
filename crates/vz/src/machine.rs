//! A running machine. It lives on the main queue (see `mainloop`): the framework wants every call
//! on the machine's queue, so each method here goes through it and waits for the framework's
//! completion, with a deadline. Call them from a thread other than the main one.

use crate::config::configuration;
use crate::delegate::Delegate;
pub use crate::delegate::Event;
use crate::objc::{describe, file_url};
use crate::vnc::Vnc;
use crate::{MachineSpec, VzError};
use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::AllocAnyThread;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::NSError;
use objc2_virtualization::{
    VZVirtioSocketConnection, VZVirtioSocketDevice, VZVirtualMachine, VZVirtualMachineState,
};
use std::os::fd::{FromRawFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What the machine is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Not running.
    Stopped,
    /// Running.
    Running,
    /// Paused.
    Paused,
    /// Failed.
    Error,
    /// Between states.
    Busy,
}

/// An Objective-C object used only on the machine's queue, or one the framework allows from any
/// thread, so it may cross threads.
pub(crate) struct OnQueue<T>(pub(crate) T);
// SAFETY: every use of the wrapped object happens inside `DispatchQueue::exec_sync` on the
// machine's queue (or is a retain/release, which is thread-safe), as the framework requires.
unsafe impl<T> Send for OnQueue<T> {}
// SAFETY: as for Send: shared access only ever reaches the object on the machine's queue.
unsafe impl<T> Sync for OnQueue<T> {}

/// A macOS virtual machine.
pub struct Machine {
    queue: &'static DispatchQueue,
    vm: OnQueue<Retained<VZVirtualMachine>>,
    _delegate: OnQueue<Retained<Delegate>>,
    vnc: Mutex<Option<OnQueue<Vnc>>>,
    ready: Mutex<Option<crate::ready::Held>>,
}

pub(crate) type Done<T> = Arc<Mutex<Option<Sender<Result<T, VzError>>>>>;

pub(crate) fn once<T>(tx: Sender<Result<T, VzError>>) -> Done<T> {
    Arc::new(Mutex::new(Some(tx)))
}

pub(crate) fn finish<T>(done: &Done<T>, r: Result<T, VzError>) {
    if let Some(tx) = done.lock().ok().and_then(|mut d| d.take()) {
        let _ = tx.send(r);
    }
}

pub(crate) fn error_of(err: *mut NSError) -> Option<String> {
    // SAFETY: the framework passes null or a valid NSError for the duration of the callback.
    unsafe { err.as_ref() }.map(describe)
}

impl Machine {
    /// Builds the machine from `spec`; `events` hears when the guest stops or the machine fails.
    ///
    /// # Errors
    /// What the framework says is wrong with the spec.
    pub fn new(spec: &MachineSpec, events: Sender<Event>) -> Result<Self, VzError> {
        let config = OnQueue(configuration(spec)?);
        let queue = DispatchQueue::main();
        let delegate = OnQueue(Delegate::new(events));
        let mut made = None;
        {
            let (q, c, d, out) = (queue, &config, &delegate, &mut made);
            queue.exec_sync(move || {
                // SAFETY: on the machine's queue, which is the queue given to the machine.
                let vm = unsafe {
                    let vm = VZVirtualMachine::initWithConfiguration_queue(
                        VZVirtualMachine::alloc(),
                        &c.0,
                        q,
                    );
                    vm.setDelegate(Some(ProtocolObject::from_ref(&*d.0)));
                    vm
                };
                *out = Some(OnQueue(vm));
            });
        }
        let vm = made.ok_or_else(|| VzError::new("the machine was not made"))?;
        Ok(Self {
            queue,
            vm,
            _delegate: delegate,
            vnc: Mutex::new(None),
            ready: Mutex::new(None),
        })
    }

    pub(crate) fn keep_ready(&self, held: crate::ready::Held) {
        if let Ok(mut slot) = self.ready.lock() {
            *slot = Some(held);
        }
    }

    /// Runs `f` on the machine's queue and returns what it returned.
    pub(crate) fn on_queue<R: Send + Default>(
        &self,
        f: impl FnOnce(&VZVirtualMachine) -> R + Send,
    ) -> R {
        let mut out = R::default();
        let (vm, slot) = (&self.vm, &mut out);
        self.queue.exec_sync(move || *slot = f(&vm.0));
        out
    }

    /// Starts an operation that ends in a completion block and waits for it.
    pub(crate) fn complete(
        &self,
        what: &str,
        timeout: Duration,
        start: impl FnOnce(&VZVirtualMachine, &block2::DynBlock<dyn Fn(*mut NSError)>) + Send,
    ) -> Result<(), VzError> {
        let (tx, rx) = channel();
        let done = once(tx);
        let what_owned = what.to_owned();
        let d = Arc::clone(&done);
        let (vm, q) = (&self.vm, self.queue);
        q.exec_sync(move || {
            let block = RcBlock::new(move |err: *mut NSError| {
                finish(
                    &d,
                    error_of(err)
                        .map_or(Ok(()), |e| Err(VzError::new(format!("{what_owned}: {e}")))),
                );
            });
            start(&vm.0, &block);
        });
        rx.recv_timeout(timeout).unwrap_or_else(|_| {
            Err(VzError::new(format!(
                "{what}: no answer in {}s",
                timeout.as_secs()
            )))
        })
    }

    /// Boots the machine, or restores it from a saved state and resumes it.
    ///
    /// # Errors
    /// The framework's, as for a missing entitlement or a state saved by another configuration.
    pub fn start(&self, restore: Option<&Path>) -> Result<(), VzError> {
        let wait = Duration::from_secs(120);
        if let Some(path) = restore {
            let url = OnQueue(file_url(path));
            // SAFETY: on the machine's queue; the URL and block outlive the call.
            self.complete("restoring the saved state", wait, |vm, b| unsafe {
                vm.restoreMachineStateFromURL_completionHandler(&url.0, b);
            })?;
            return self.resume();
        }
        // SAFETY: on the machine's queue.
        self.complete("starting", wait, |vm, b| unsafe {
            vm.startWithCompletionHandler(b)
        })
    }

    /// Serves the screen over VNC on `port` of 127.0.0.1, guarded by `password`.
    ///
    /// # Errors
    /// When this macOS has no VNC server in its framework.
    pub fn serve_screen(&self, port: u16, password: &str) -> Result<(), VzError> {
        let made: Option<Result<OnQueue<Vnc>, VzError>> =
            self.on_queue(|vm| Some(Vnc::start(vm, port, password).map(OnQueue)));
        let vnc = made.ok_or_else(|| VzError::new("the VNC server was not made"))??;
        if let Ok(mut slot) = self.vnc.lock() {
            *slot = Some(vnc);
        }
        Ok(())
    }

    /// What the machine is doing now.
    #[must_use]
    pub fn state(&self) -> State {
        // SAFETY: on the machine's queue.
        let s = self.on_queue(|vm| Some(unsafe { vm.state() }));
        match s {
            Some(VZVirtualMachineState::Stopped) => State::Stopped,
            Some(VZVirtualMachineState::Running) => State::Running,
            Some(VZVirtualMachineState::Paused) => State::Paused,
            Some(VZVirtualMachineState::Error) => State::Error,
            _ => State::Busy,
        }
    }

    /// Asks the guest to shut down, as its power button would.
    ///
    /// # Errors
    /// When the machine cannot be asked now.
    pub fn request_stop(&self) -> Result<(), VzError> {
        let r: Option<Result<(), String>> = self.on_queue(|vm| {
            // SAFETY: on the machine's queue.
            Some(unsafe { vm.requestStopWithError() }.map_err(|e| describe(&e)))
        });
        r.unwrap_or(Ok(()))
            .map_err(|e| VzError::new(format!("asking the guest to stop: {e}")))
    }

    /// Stops the machine at once, as pulling the plug would.
    ///
    /// # Errors
    /// The framework's.
    pub fn stop(&self) -> Result<(), VzError> {
        if let Ok(mut slot) = self.vnc.lock() {
            slot.take();
        }
        // SAFETY: on the machine's queue.
        self.complete("stopping", Duration::from_secs(30), |vm, b| unsafe {
            vm.stopWithCompletionHandler(b);
        })
    }

    /// Pauses the machine and saves its whole state to `path`; it stays paused.
    ///
    /// # Errors
    /// The framework's, as for a machine built without `suspendable`.
    pub fn suspend(&self, path: &Path) -> Result<(), VzError> {
        let wait = Duration::from_secs(300);
        // SAFETY: on the machine's queue.
        self.complete("pausing", wait, |vm, b| unsafe {
            vm.pauseWithCompletionHandler(b)
        })?;
        let url = OnQueue(file_url(path));
        // SAFETY: on the machine's queue; the URL and block outlive the call.
        self.complete("saving the state", wait, |vm, b| unsafe {
            vm.saveMachineStateToURL_completionHandler(&url.0, b);
        })
    }

    /// Runs a paused machine on; one that runs already is left so.
    ///
    /// # Errors
    /// The framework's.
    pub fn resume(&self) -> Result<(), VzError> {
        if self.state() == State::Running {
            return Ok(());
        }
        // SAFETY: on the machine's queue.
        self.complete("resuming", Duration::from_secs(120), |vm, b| unsafe {
            vm.resumeWithCompletionHandler(b);
        })
    }

    /// Connects to a vsock port of the guest.
    ///
    /// # Errors
    /// When nothing in the guest listens there, or the machine has no vsock device.
    pub fn connect(&self, port: u32, timeout: Duration) -> Result<UnixStream, VzError> {
        let (tx, rx) = channel::<Result<OnQueue<OwnedFd>, VzError>>();
        let done = once(tx);
        let (vm, d) = (&self.vm, Arc::clone(&done));
        self.queue.exec_sync(move || {
            // SAFETY: on the machine's queue; the device is the configuration's vsock device.
            unsafe {
                let Some(dev) = vm.0.socketDevices().firstObject() else {
                    finish(&d, Err(VzError::new("the machine has no vsock device")));
                    return;
                };
                let Ok(dev) = dev.downcast::<VZVirtioSocketDevice>() else {
                    finish(
                        &d,
                        Err(VzError::new("the machine's socket device is not virtio")),
                    );
                    return;
                };
                let d2 = Arc::clone(&d);
                let block = RcBlock::new(
                    move |conn: *mut VZVirtioSocketConnection, err: *mut NSError| {
                        // SAFETY: the framework passes a valid connection or null for the callback.
                        let r = match conn.as_ref() {
                            Some(c) => {
                                // The connection closes its descriptor when released: keep a copy.
                                let fd = libc::dup(c.fileDescriptor());
                                if fd < 0 {
                                    Err(VzError::new("could not keep the vsock connection"))
                                } else {
                                    Ok(OnQueue(OwnedFd::from_raw_fd(fd)))
                                }
                            }
                            None => Err(VzError::new(format!(
                                "vsock port {port}: {}",
                                error_of(err).unwrap_or_else(|| "refused".into())
                            ))),
                        };
                        finish(&d2, r);
                    },
                );
                dev.connectToPort_completionHandler(port, &block);
            }
        });
        let fd = rx
            .recv_timeout(timeout)
            .unwrap_or_else(|_| Err(VzError::new(format!("vsock port {port}: no answer"))))?;
        Ok(UnixStream::from(fd.0))
    }
}
