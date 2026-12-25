//! A machine's disk left attached to this Mac by a `twin` that was cut while it wrote on it
//! (docs/CONTRACT.md T12): `hdiutil` keeps it, mounted or not, after that process is gone, and its
//! folder cannot be removed or its space freed until it is let go.

use crate::vm_disk::{run, whole_disk};
use std::path::Path;
use twin_core::code::Failure;

/// The disk (`diskN`) of the image file that `is_it`, in `hdiutil info`'s answer: for each image a
/// block of `key : value` lines, its path as it was attached by, and then of its devices.
fn attached(info: &str, is_it: impl Fn(&Path) -> bool) -> Option<&str> {
    info.split("\n====").find_map(|block| {
        let path = block.lines().find_map(|l| {
            let (key, value) = l.split_once(':')?;
            (key.trim_end() == "image-path").then(|| value.trim())
        });
        path.filter(|p| is_it(Path::new(p)))
            .and_then(|_| whole_disk(block))
    })
}

/// Whether two paths lead to one file, whatever links they go through.
fn same(a: &Path, b: &Path) -> bool {
    a.canonicalize()
        .is_ok_and(|a| b.canonicalize().is_ok_and(|b| a == b))
}

/// Unmounts and detaches the disk image `image` if this Mac has it attached.
///
/// # Errors
/// `engine` when it stays attached.
pub(crate) fn let_go(image: &Path) -> Result<(), Failure> {
    let info = run("hdiutil", &["info".as_ref()])?;
    let Some(disk) = attached(&info, |p| same(p, image)) else {
        return Ok(());
    };
    run(
        "hdiutil",
        &["detach".as_ref(), disk.as_ref(), "-force".as_ref()],
    )
    .map(drop)
}

#[cfg(test)]
#[path = "vm_disk_left_tests.rs"]
mod tests;
