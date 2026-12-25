//! What the golden settings leave of a macOS image's Remote Login (docs/CONTRACT.md T43).
use super::GOLDEN;

/// The file goes first in sshd's folder, as sshd keeps the first value it reads, and is there
/// before the service is turned on.
#[test]
fn remote_login_is_turned_on_only_once_it_takes_no_password() {
    let at = |text: &str| GOLDEN.find(text).unwrap_or_else(|| panic!("no {text}"));
    let refused = at("PasswordAuthentication no\\nKbdInteractiveAuthentication no\\n");
    let file = at("tee /etc/ssh/sshd_config.d/000-");
    let on = at("launchctl enable system/com.openssh.sshd");
    assert!(refused < file && file < on);
}
