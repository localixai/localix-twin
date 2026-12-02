//! The endpoint forms.

use super::{AgentUrl, ScreenUrl};

#[test]
fn screen_with_and_without_password() {
    let a = ScreenUrl::parse("vnc://:secret@127.0.0.1:5900").unwrap();
    assert_eq!(
        (a.password(), a.host(), a.port()),
        (Some("secret"), "127.0.0.1", 5900)
    );
    let b = ScreenUrl::parse("vnc://localhost:1").unwrap();
    assert_eq!((b.password(), b.port()), (None, 1));
    assert_eq!(b.as_str(), "vnc://localhost:1");
    for bad in ["http://x:1", "vnc://x", "vnc://:1", "vnc://x:port"] {
        assert!(ScreenUrl::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn agent_forms() {
    assert!(matches!(
        AgentUrl::parse("tcp://127.0.0.1:7000").unwrap(),
        AgentUrl::Tcp { port: 7000, .. }
    ));
    assert_eq!(
        AgentUrl::parse("unix:/tmp/a.sock").unwrap().to_text(),
        "unix:/tmp/a.sock"
    );
    assert_eq!(
        AgentUrl::parse("vsock:1024").unwrap(),
        AgentUrl::Vsock { port: 1024 }
    );
    assert!(AgentUrl::parse("ssh://x").is_err());
}
