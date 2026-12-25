//! Tests of who holds a bundle.

use super::{CONTROL, RUN_JSON, held};
use std::os::unix::net::{UnixDatagram, UnixListener};

#[test]
fn a_runner_whose_record_cannot_be_read_holds_its_bundle_while_its_socket_answers() {
    let dir = std::env::temp_dir().join(format!("twin-held-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(RUN_JSON), "{\"version\":9}").unwrap();
    let runner = UnixListener::bind(dir.join(CONTROL)).unwrap();
    assert!(held(&dir));
    // Another socket's file, not that one closed: a program another test starts meanwhile has a
    // copy of the listener for an instant, and it would still answer.
    std::fs::remove_file(dir.join(CONTROL)).unwrap();
    let mute = UnixDatagram::bind(dir.join(CONTROL)).unwrap();
    assert!(!held(&dir), "the socket's file alone holds nothing");
    drop((runner, mute));
    std::fs::remove_dir_all(dir).unwrap();
}
