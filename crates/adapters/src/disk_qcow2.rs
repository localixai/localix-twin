//! A qcow2 image written out as a raw disk (docs/CONTRACT.md T54): the core says what each guest
//! cluster is; this reads the tables and clusters, inflates the compressed ones and writes every
//! cluster that is not all zeros at its place in a sparse file of the guest disk's size, so the
//! raw disk takes only what the image holds.

use std::fs::File;
use std::os::unix::fs::FileExt;
use std::path::Path;
use twin_core::code::{Code, Failure};
use twin_core::qcow2::{Cluster, HEADER_BYTES, Header, entries};

fn engine(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {e}"))
}

fn read_at(f: &File, offset: u64, len: u64) -> Result<Vec<u8>, Failure> {
    let n = usize::try_from(len).map_err(|e| engine("a table too large", e))?;
    let mut buf = vec![0u8; n];
    f.read_exact_at(&mut buf, offset)
        .map_err(|e| engine(&format!("cannot read {len} bytes at {offset}"), e))?;
    Ok(buf)
}

/// Up to `len` bytes at `offset`: a compressed cluster's last sectors may run past the file's end.
fn read_upto(f: &File, offset: u64, len: u64) -> Result<Vec<u8>, Failure> {
    let n = usize::try_from(len).map_err(|e| engine("a cluster too large", e))?;
    let mut buf = vec![0u8; n];
    let mut got = 0;
    while got < n {
        let at = offset + u64::try_from(got).unwrap_or(u64::MAX);
        match f.read_at(buf.get_mut(got..).unwrap_or_default(), at) {
            Ok(0) => break,
            Ok(k) => got += k,
            Err(e) => return Err(engine(&format!("cannot read at {at}"), e)),
        }
    }
    buf.truncate(got);
    Ok(buf)
}

/// One guest cluster's bytes, or `None` when it reads as zeros.
fn cluster(f: &File, h: &Header, c: Cluster) -> Result<Option<Vec<u8>>, Failure> {
    let size = h.cluster_size();
    let bytes = match c {
        Cluster::Zero => return Ok(None),
        Cluster::Data(at) => read_at(f, at, size)?,
        Cluster::Compressed { offset, len } => {
            let raw = read_upto(f, offset, len)?;
            let limit = usize::try_from(size).map_err(|e| engine("cluster size", e))?;
            let mut out = miniz_oxide::inflate::decompress_to_vec_with_limit(&raw, limit)
                .map_err(|e| engine(&format!("a compressed cluster at {offset}"), e))?;
            out.resize(limit, 0);
            out
        }
    };
    Ok(bytes.iter().any(|&b| b != 0).then_some(bytes))
}

/// Writes the qcow2 image `from` as the raw disk `to` (made or replaced), the disk at least
/// `min_size` bytes (the guest grows its file system into the rest). `say` hears the progress, a
/// line every tenth of the way.
///
/// # Errors
/// `engine` for an image this cannot read, or a disk that refuses.
pub fn to_raw(from: &Path, to: &Path, min_size: u64, say: &dyn Fn(&str)) -> Result<(), Failure> {
    let f = File::open(from).map_err(|e| engine(&format!("cannot open {}", from.display()), e))?;
    let h = Header::parse(&read_upto(&f, 0, HEADER_BYTES as u64)?)?;
    let l1 = entries(&read_at(&f, h.l1_offset, h.l1_bytes())?);
    let out = File::create(to).map_err(|e| engine(&format!("cannot make {}", to.display()), e))?;
    out.set_len(h.size.max(min_size))
        .map_err(|e| engine("cannot size the disk", e))?;
    let size = h.cluster_size();
    let mut told = 0;
    for (i, l1e) in l1.iter().enumerate() {
        let base = u64::try_from(i).unwrap_or(u64::MAX) * h.l1_span();
        let Some(l2_at) = Header::l2_offset(*l1e) else {
            continue;
        };
        let l2 = entries(&read_at(&f, l2_at, size)?);
        for (j, l2e) in l2.iter().enumerate() {
            let at = base + u64::try_from(j).unwrap_or(u64::MAX) * size;
            if at >= h.size {
                break;
            }
            if let Some(bytes) = cluster(&f, &h, h.cluster(*l2e))? {
                let n = usize::try_from((h.size - at).min(size)).unwrap_or(bytes.len());
                out.write_all_at(bytes.get(..n).unwrap_or(&bytes), at)
                    .map_err(|e| engine("cannot write the disk", e))?;
            }
        }
        let tenth = (i + 1) * 10 / l1.len().max(1);
        if tenth > told {
            told = tenth;
            say(&format!("writing the disk: {}%", tenth * 10));
        }
    }
    out.sync_all()
        .map_err(|e| engine("cannot write the disk", e))
}

#[cfg(test)]
#[path = "disk_qcow2_tests.rs"]
mod tests;
