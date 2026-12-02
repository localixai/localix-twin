//! Screenshots as PNG (docs/CONTRACT.md T9): 8-bit RGB with the fast deflate, so a 1568x1176
//! shot encodes inside its budget (bench/budgets.json).

use twin_core::code::{Code, Failure};

/// Encodes `rgb` (`width * height * 3` bytes) as a PNG.
///
/// # Errors
/// `engine` when the encoder refuses (a size of zero, or short data).
pub fn encode(width: u32, height: u32, rgb: &[u8]) -> Result<Vec<u8>, Failure> {
    let fail =
        |e: png::EncodingError| Failure::new(Code::Engine, format!("cannot encode the PNG: {e}"));
    let mut out = Vec::with_capacity(rgb.len() / 3);
    let mut enc = png::Encoder::new(&mut out, width, height);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    let mut writer = enc.write_header().map_err(fail)?;
    writer.write_image_data(rgb).map_err(fail)?;
    writer.finish().map_err(fail)?;
    Ok(out)
}

/// A solid-colour image, for a wallpaper (docs/CONTRACT.md T27).
///
/// # Errors
/// `engine` when the encoder refuses.
pub fn solid(rgb: [u8; 3], width: u32, height: u32) -> Result<Vec<u8>, Failure> {
    let pixels = usize::try_from(u64::from(width) * u64::from(height)).unwrap_or(0);
    let data: Vec<u8> = std::iter::repeat_n(rgb, pixels).flatten().collect();
    encode(width, height, &data)
}
