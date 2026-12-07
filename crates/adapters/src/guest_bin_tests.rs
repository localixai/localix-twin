//! Where the Linux agent is looked for.

use super::{RELEASED, WINDOWS, candidates, candidates_of};
use std::path::{Path, PathBuf};

#[test]
fn the_variable_then_the_release_then_the_checkout() {
    let c = candidates(Path::new("/w/target/release/twin"), Some("/x/agent"));
    assert_eq!(
        c,
        vec![
            PathBuf::from("/x/agent"),
            PathBuf::from("/w/target/release").join(RELEASED),
            PathBuf::from("/w/target/release/../share/localix-twin").join(RELEASED),
            PathBuf::from("/w/target/aarch64-unknown-linux-musl/release/twin"),
        ]
    );
    assert_eq!(candidates(Path::new("/usr/local/bin/twin"), None).len(), 3);
}

#[test]
fn the_windows_agent_is_looked_for_as_its_release_and_its_build_name_it() {
    let c = candidates_of(WINDOWS, Path::new("/w/target/release/twin"), None);
    assert_eq!(
        c.last(),
        Some(&PathBuf::from(
            "/w/target/aarch64-pc-windows-gnullvm/release/twin.exe"
        ))
    );
    assert_eq!(
        c[0],
        PathBuf::from("/w/target/release/twin-windows-arm64.exe")
    );
}
