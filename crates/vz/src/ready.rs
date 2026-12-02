//! The guest's "I am up": its agent connects once to a vsock port of the host when it starts, and
//! the machine hears it as [`Event::GuestReady`]. The connection is refused: its arrival is the
//! whole message, so nothing waits on a timer for a guest to boot.

use crate::delegate::Event;
use crate::machine::{Machine, OnQueue};
use objc2::rc::Retained;
use objc2::runtime::{NSObject, ProtocolObject};
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send};
use objc2_foundation::NSObjectProtocol;
use objc2_virtualization::{
    VZVirtioSocketConnection, VZVirtioSocketDevice, VZVirtioSocketListener,
    VZVirtioSocketListenerDelegate,
};
use std::sync::Mutex;
use std::sync::mpsc::Sender;

pub(crate) struct Ivars {
    events: Mutex<Sender<Event>>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and this class adds no Drop.
    #[unsafe(super(NSObject))]
    #[name = "LocalixVmReadyListener"]
    #[ivars = Ivars]
    pub(crate) struct ReadyDelegate;

    // SAFETY: NSObjectProtocol has no requirements.
    unsafe impl NSObjectProtocol for ReadyDelegate {}

    // SAFETY: the method below matches the protocol's signature.
    unsafe impl VZVirtioSocketListenerDelegate for ReadyDelegate {
        #[unsafe(method(listener:shouldAcceptNewConnection:fromSocketDevice:))]
        fn should_accept(
            &self,
            _listener: &VZVirtioSocketListener,
            _connection: &VZVirtioSocketConnection,
            _device: &VZVirtioSocketDevice,
        ) -> bool {
            if let Ok(tx) = self.ivars().events.lock() {
                let _ = tx.send(Event::GuestReady);
            }
            false
        }
    }
);

impl ReadyDelegate {
    fn new(events: Sender<Event>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(Ivars {
            events: Mutex::new(events),
        });
        // SAFETY: NSObject's init on a freshly allocated object with its ivars set.
        unsafe { msg_send![super(this), init] }
    }
}

/// The listener and its delegate, kept alive as long as the machine.
pub(crate) type Held = OnQueue<(Retained<VZVirtioSocketListener>, Retained<ReadyDelegate>)>;

impl Machine {
    /// Hears the guest's agent announce itself on vsock `port` of the host: each connection
    /// there sends [`Event::GuestReady`] to `events`.
    ///
    /// # Errors
    /// When the machine has no virtio socket device.
    pub fn listen_ready(&self, port: u32, events: Sender<Event>) -> Result<(), crate::VzError> {
        let delegate = ReadyDelegate::new(events);
        let held: Option<Held> = self.on_queue(|vm| {
            // SAFETY: on the machine's queue; the listener and delegate live as long as `held`.
            unsafe {
                let dev = vm.socketDevices().firstObject()?;
                let dev = dev.downcast::<VZVirtioSocketDevice>().ok()?;
                let listener = VZVirtioSocketListener::new();
                listener.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
                dev.setSocketListener_forPort(&listener, port);
                Some(OnQueue((listener, delegate.clone())))
            }
        });
        let held = held.ok_or_else(|| crate::VzError::new("the machine has no vsock device"))?;
        self.keep_ready(held);
        Ok(())
    }
}
