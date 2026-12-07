//! The install medium written (docs/CONTRACT.md T59): the core's FAT32 plan put into a sparse file,
//! its bytes where the plan says and each file's whole content at its run of clusters; the rest is
//! never written, so the disk takes only what it holds.

use std::fs::{self, File};
use std::io::{Seek, SeekFrom};
use std::path::{Path, PathBuf};
use twin_core::code::{Code, Failure};
use twin_core::fat32::{Image, Piece};

fn engine(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {e}"))
}

/// Writes `img` to `to`; `files[i]` is the host file of entry `i` (none for a folder). Nothing is
/// left at `to` when it fails.
///
/// # Errors
/// `engine` when a file is missing, is not the size the plan was made for, or cannot be written.
pub fn write(img: &Image, files: &[Option<PathBuf>], to: &Path) -> Result<(), Failure> {
    let made = write_all(img, files, to);
    if made.is_err() {
        let _ = fs::remove_file(to);
    }
    made
}

fn write_all(img: &Image, files: &[Option<PathBuf>], to: &Path) -> Result<(), Failure> {
    let mut out = File::create(to).map_err(|e| engine("cannot make the medium", e))?;
    out.set_len(img.size)
        .map_err(|e| engine("cannot size the medium", e))?;
    for (offset, piece) in &img.writes {
        out.seek(SeekFrom::Start(*offset))
            .map_err(|e| engine("cannot seek in the medium", e))?;
        match piece {
            Piece::Bytes(b) => std::io::Write::write_all(&mut out, b),
            Piece::File { entry, len } => {
                let src = files
                    .get(*entry)
                    .and_then(Option::as_ref)
                    .ok_or_else(|| engine("the medium", format!("no file for entry {entry}")))?;
                let mut f = File::open(src).map_err(|e| engine("cannot read", e))?;
                let size = f.metadata().map(|m| m.len()).unwrap_or(u64::MAX);
                if size != *len {
                    return Err(engine(
                        "the medium",
                        format!("{} is {size} bytes, planned as {len}", src.display()),
                    ));
                }
                std::io::copy(&mut f, &mut out).map(drop)
            }
        }
        .map_err(|e| engine("cannot write the medium", e))?;
    }
    out.sync_all()
        .map_err(|e| engine("cannot write the medium", e))
}

#[cfg(test)]
#[path = "fat_disk_tests.rs"]
mod tests;
