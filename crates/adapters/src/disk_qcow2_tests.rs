//! A small qcow2 image built by the spec's layout becomes the raw disk it describes.

use super::to_raw;

const CB: u32 = 9; // 512-byte clusters: 64 entries an L2 table, 32 KiB an L1 entry.
const CS: u64 = 1 << CB;

fn put(img: &mut Vec<u8>, at: u64, bytes: &[u8]) {
    let at = usize::try_from(at).unwrap();
    if img.len() < at + bytes.len() {
        img.resize(at + bytes.len(), 0);
    }
    img[at..at + bytes.len()].copy_from_slice(bytes);
}

/// Guest: cluster 0 data `a`, cluster 1 compressed `b`, cluster 2 zero flag, cluster 3 unwritten,
/// and in the second L1 range cluster 64 data `c`. Size 40000 bytes (not a cluster multiple).
fn image() -> (Vec<u8>, Vec<u8>) {
    let size = 40_000u64;
    let mut img = vec![0u8; 112];
    img[..4].copy_from_slice(b"QFI\xfb");
    img[4..8].copy_from_slice(&3u32.to_be_bytes());
    img[20..24].copy_from_slice(&CB.to_be_bytes());
    img[24..32].copy_from_slice(&size.to_be_bytes());
    img[36..40].copy_from_slice(&2u32.to_be_bytes());
    img[40..48].copy_from_slice(&CS.to_be_bytes());
    let copied = 1u64 << 63;
    put(&mut img, CS, &(copied | (2 * CS)).to_be_bytes());
    put(&mut img, CS + 8, &(copied | (3 * CS)).to_be_bytes());
    let a = vec![0xaa; 512];
    let mut b: Vec<u8> = (0..512u32).map(|i| u8::try_from(i % 7).unwrap()).collect();
    b[0] = 1;
    let c = vec![0xcc; 512];
    let z = miniz_oxide::deflate::compress_to_vec(&b, 6);
    let z_at = 6 * CS + 17;
    // Compressed descriptor for 512-byte clusters: offset in 62 - 1 = 61 bits, 1 sector bit.
    let sectors = (z_at % 512 + u64::try_from(z.len()).unwrap()).div_ceil(512) - 1;
    assert!(sectors <= 1);
    put(&mut img, 2 * CS, &(copied | (4 * CS)).to_be_bytes());
    put(
        &mut img,
        2 * CS + 8,
        &((1 << 62) | (sectors << 61) | z_at).to_be_bytes(),
    );
    put(&mut img, 2 * CS + 16, &1u64.to_be_bytes());
    put(&mut img, 3 * CS, &(copied | (5 * CS)).to_be_bytes());
    put(&mut img, 4 * CS, &a);
    put(&mut img, 5 * CS, &c);
    put(&mut img, z_at, &z);
    let mut raw = vec![0u8; usize::try_from(size).unwrap()];
    raw[..512].copy_from_slice(&a);
    raw[512..1024].copy_from_slice(&b);
    raw[32_768..33_280].copy_from_slice(&c);
    (img, raw)
}

#[test]
fn every_kind_of_cluster_lands_where_the_guest_reads_it() {
    let dir = std::env::temp_dir().join(format!("twin-qcow2-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (img, raw) = image();
    std::fs::write(dir.join("a.qcow2"), img).unwrap();
    to_raw(&dir.join("a.qcow2"), &dir.join("a.raw"), 0, &|_| {}).unwrap();
    assert_eq!(std::fs::read(dir.join("a.raw")).unwrap(), raw);
    to_raw(&dir.join("a.qcow2"), &dir.join("b.raw"), 1 << 20, &|_| {}).unwrap();
    let grown = std::fs::read(dir.join("b.raw")).unwrap();
    assert_eq!((grown.len(), &grown[..raw.len()]), (1 << 20, &raw[..]));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn another_format_is_refused() {
    let dir = std::env::temp_dir().join(format!("twin-qcow2-no-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("x"), b"just bytes").unwrap();
    let e = to_raw(&dir.join("x"), &dir.join("y"), 0, &|_| {}).unwrap_err();
    assert_eq!(e.code.as_str(), "engine");
    let _ = std::fs::remove_dir_all(&dir);
}
