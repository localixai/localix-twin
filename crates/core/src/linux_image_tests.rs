//! The pinned image and the seed's text.

use super::{UBUNTU, digest_matches, meta_data};

#[test]
fn the_image_is_pinned_to_a_dated_release_and_its_digest() {
    assert!(UBUNTU.url.contains("/release-20261203/"), "{}", UBUNTU.url);
    assert!(UBUNTU.url.ends_with("arm64.img"));
    assert_eq!(UBUNTU.sha256.len(), 64);
    assert!(UBUNTU.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
}

#[test]
fn a_digest_is_read_from_shasum_output() {
    let out = format!("{}  /cache/x.img\n", UBUNTU.sha256.to_uppercase());
    assert!(digest_matches(&out, UBUNTU.sha256));
    assert!(!digest_matches("deadbeef  x", UBUNTU.sha256));
    assert!(!digest_matches("", UBUNTU.sha256));
}

#[test]
fn meta_data_names_one_instance() {
    assert_eq!(
        meta_data("ubuntu"),
        "instance-id: twin-ubuntu\nlocal-hostname: twin\n"
    );
}
