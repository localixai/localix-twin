//! What a machine is given of this Mac.
use super::console;
use objc2_virtualization::VZSpiceAgentPortAttachment;

#[test]
fn a_machine_does_not_share_this_macs_clipboard() {
    let dev = console();
    // SAFETY: port 0 is the one `console` set; reading it and its attachment takes no more.
    let shares = unsafe {
        dev.ports()
            .objectAtIndexedSubscript(0)
            .and_then(|port| port.attachment())
            .and_then(|a| a.downcast::<VZSpiceAgentPortAttachment>().ok())
            .map(|spice| spice.sharesClipboard())
    };
    assert_eq!(shares, Some(false));
}
