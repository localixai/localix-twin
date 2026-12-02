//! The machine's delegate: the framework tells it when the guest stops or the machine fails, and
//! it passes that on as an [`Event`] to whoever runs the machine.

use crate::objc::describe;
use objc2::rc::Retained;
use objc2::runtime::NSObject;
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send};
use objc2_foundation::{NSError, NSObjectProtocol};
use objc2_virtualization::{VZVirtualMachine, VZVirtualMachineDelegate};
use std::sync::Mutex;
use std::sync::mpsc::Sender;

/// What the framework said about a running machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// The guest shut itself down.
    GuestStopped,
    /// The machine stopped because of an error.
    Failed(String),
    /// The guest's agent announced itself: the guest is up and can run commands.
    GuestReady,
}

pub(crate) struct Ivars {
    events: Mutex<Sender<Event>>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and this class adds no Drop.
    #[unsafe(super(NSObject))]
    #[name = "LocalixVmMachineDelegate"]
    #[ivars = Ivars]
    pub(crate) struct Delegate;

    // SAFETY: NSObjectProtocol has no requirements.
    unsafe impl NSObjectProtocol for Delegate {}

    // SAFETY: the methods below match the protocol's signatures.
    unsafe impl VZVirtualMachineDelegate for Delegate {
        #[unsafe(method(guestDidStopVirtualMachine:))]
        fn guest_did_stop(&self, _vm: &VZVirtualMachine) {
            self.send(Event::GuestStopped);
        }

        #[unsafe(method(virtualMachine:didStopWithError:))]
        fn did_stop_with_error(&self, _vm: &VZVirtualMachine, error: &NSError) {
            self.send(Event::Failed(describe(error)));
        }
    }
);

impl Delegate {
    pub(crate) fn new(events: Sender<Event>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(Ivars {
            events: Mutex::new(events),
        });
        // SAFETY: NSObject's init on a freshly allocated object with its ivars set.
        unsafe { msg_send![super(this), init] }
    }

    fn send(&self, event: Event) {
        if let Ok(tx) = self.ivars().events.lock() {
            let _ = tx.send(event);
        }
    }
}
