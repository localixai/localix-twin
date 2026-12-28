//! The Linux image's source and its first boot's seed, as values (docs/CONTRACT.md T54): Ubuntu's
//! minimal cloud image for arm64, pinned to one dated release and its published SHA-256, and the
//! `meta-data` cloud-init reads beside `user-data` on the seed disk.

/// A cloud image a Linux image is made from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudImage {
    /// What it is, for people.
    pub name: &'static str,
    /// Where it is downloaded from.
    pub url: &'static str,
    /// Its SHA-256, as Ubuntu's `SHA256SUMS` beside it gives it.
    pub sha256: &'static str,
    /// Its bytes.
    pub size: u64,
    /// The file it is kept as in the cache.
    pub file: &'static str,
}

/// Ubuntu 24.04 LTS, minimal cloud image, arm64, release 2026-12-03 (a qcow2 of 210 MB holding a
/// 3.5 GiB disk).
pub const UBUNTU: CloudImage = CloudImage {
    name: "Ubuntu 24.04 LTS (minimal, release 20261203)",
    url: "https://cloud-images.ubuntu.com/minimal/releases/noble/release-20261203/ubuntu-24.04-minimal-cloudimg-arm64.img",
    sha256: "2918d259f1cf0139b452a6c77d780bda5bffd32368f9065931273947737910f7",
    size: 209_649_664,
    file: "ubuntu-24.04-minimal-cloudimg-arm64-20261203.img",
};

/// The seed disk's volume label, which cloud-init's NoCloud source looks for.
pub const SEED_LABEL: &str = "cidata";

/// The disk a new Linux image gets unless told, in GiB: a sparse file the guest grows into.
pub const DEFAULT_DISK_GIB: u64 = 32;

/// cloud-init's `meta-data` for the image's first boot: one instance, named after the image.
#[must_use]
pub fn meta_data(image: &str) -> String {
    format!("instance-id: twin-{image}\nlocal-hostname: twin\n")
}

/// Whether a line of `sha256sum`-style output names `want` as the file's digest.
#[must_use]
pub fn digest_matches(output: &str, want: &str) -> bool {
    output
        .split_whitespace()
        .next()
        .is_some_and(|got| got.eq_ignore_ascii_case(want))
}

#[cfg(test)]
#[path = "linux_image_tests.rs"]
mod tests;
