//! The qcow2 header and cluster descriptors, against bytes written by the spec's layout.

use super::{Cluster, Header, entries};

fn header(version: u32, cluster_bits: u32, size: u64) -> Vec<u8> {
    let mut b = vec![0u8; 112];
    b[..4].copy_from_slice(b"QFI\xfb");
    b[4..8].copy_from_slice(&version.to_be_bytes());
    b[20..24].copy_from_slice(&cluster_bits.to_be_bytes());
    b[24..32].copy_from_slice(&size.to_be_bytes());
    b[36..40].copy_from_slice(&7u32.to_be_bytes());
    b[40..48].copy_from_slice(&0x3_0000u64.to_be_bytes());
    b
}

#[test]
fn a_cloud_image_header_reads() {
    let h = Header::parse(&header(3, 16, 3_758_096_384)).unwrap();
    assert_eq!(
        (h.cluster_size(), h.l2_entries(), h.l1_span()),
        (65_536, 8192, 512 << 20)
    );
    assert_eq!(
        (h.size, h.l1_size, h.l1_offset, h.l1_bytes()),
        (3_758_096_384, 7, 0x3_0000, 56)
    );
}

#[test]
fn what_it_cannot_read_is_refused() {
    assert!(Header::parse(b"not a disk at all, not at all, no").is_err());
    let mut backed = header(3, 16, 1);
    backed[15] = 1;
    assert!(Header::parse(&backed).is_err(), "a backing file");
    let mut enc = header(3, 16, 1);
    enc[35] = 1;
    assert!(Header::parse(&enc).is_err(), "encrypted");
    let mut zstd = header(3, 16, 1);
    zstd[79] = 0b1000;
    assert!(Header::parse(&zstd).is_err(), "another compression type");
    let mut dirty = header(3, 16, 1);
    dirty[79] = 0b01;
    assert!(Header::parse(&dirty).is_ok(), "dirty is only a state");
    assert!(Header::parse(&header(4, 16, 1)).is_err());
}

#[test]
fn clusters_read_as_the_spec_lays_them_out() {
    let h = Header::parse(&header(3, 16, 1 << 30)).unwrap();
    assert_eq!(h.cluster(0), Cluster::Zero);
    assert_eq!(h.cluster((1 << 63) | 0x5_0000), Cluster::Data(0x5_0000));
    assert_eq!(
        h.cluster((1 << 63) | 0x5_0000 | 1),
        Cluster::Zero,
        "zero flag"
    );
    // 64 KiB clusters: the offset takes 62 - 8 = 54 bits, the sector count the 8 above.
    let entry = (1 << 62) | (3 << 54) | 0x1234_5678;
    assert_eq!(
        h.cluster(entry),
        Cluster::Compressed {
            offset: 0x1234_5678,
            len: 4 * 512 - (0x1234_5678 & 511),
        }
    );
    assert_eq!(Header::l2_offset(0), None);
    assert_eq!(Header::l2_offset((1 << 63) | 0x7_0000), Some(0x7_0000));
}

#[test]
fn version_2_has_no_zero_flag() {
    let h = Header::parse(&header(2, 16, 1 << 30)).unwrap();
    assert_eq!(h.cluster(0x5_0000 | 1), Cluster::Data(0x5_0000));
}

#[test]
fn table_entries_are_big_endian() {
    let mut b = 0x0102_0304_0506_0708u64.to_be_bytes().to_vec();
    b.extend([0xff; 3]);
    assert_eq!(entries(&b), vec![0x0102_0304_0506_0708]);
}
