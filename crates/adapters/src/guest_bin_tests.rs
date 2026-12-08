//! Where the Linux agent is looked for.

use super::{RELEASED, candidates};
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
