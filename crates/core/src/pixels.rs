//! RFB pixel formats (RFB 3.8, section 7.4). The client asks for one format, 32-bit true colour,
//! little-endian, red at bit 16: each pixel arrives as the bytes blue, green, red, padding.

/// A pixel format as RFB carries it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelFormat {
    /// Bits per pixel: 8, 16 or 32.
    pub bits_per_pixel: u8,
    /// Useful bits.
    pub depth: u8,
    /// Multi-byte pixels are big-endian.
    pub big_endian: bool,
    /// True colour rather than a colour map.
    pub true_colour: bool,
    /// Largest red value.
    pub red_max: u16,
    /// Largest green value.
    pub green_max: u16,
    /// Largest blue value.
    pub blue_max: u16,
    /// Red's shift.
    pub red_shift: u8,
    /// Green's shift.
    pub green_shift: u8,
    /// Blue's shift.
    pub blue_shift: u8,
}

/// The format the client always asks for (T33).
pub const WANTED: PixelFormat = PixelFormat {
    bits_per_pixel: 32,
    depth: 24,
    big_endian: false,
    true_colour: true,
    red_max: 255,
    green_max: 255,
    blue_max: 255,
    red_shift: 16,
    green_shift: 8,
    blue_shift: 0,
};

/// Bytes per pixel of the wanted format.
pub const BYTES: usize = 4;

impl PixelFormat {
    /// Bytes per pixel.
    #[must_use]
    pub fn bytes(&self) -> usize {
        usize::from(self.bits_per_pixel / 8).max(1)
    }

    /// The 16 bytes of the format on the wire.
    #[must_use]
    pub fn to_bytes(&self) -> [u8; 16] {
        let [rm0, rm1] = self.red_max.to_be_bytes();
        let [gm0, gm1] = self.green_max.to_be_bytes();
        let [bm0, bm1] = self.blue_max.to_be_bytes();
        [
            self.bits_per_pixel,
            self.depth,
            u8::from(self.big_endian),
            u8::from(self.true_colour),
            rm0,
            rm1,
            gm0,
            gm1,
            bm0,
            bm1,
            self.red_shift,
            self.green_shift,
            self.blue_shift,
            0,
            0,
            0,
        ]
    }

    /// Reads the 16 bytes of a format.
    #[must_use]
    pub fn from_bytes(b: &[u8; 16]) -> Self {
        let [
            bpp,
            depth,
            be,
            tc,
            rm0,
            rm1,
            gm0,
            gm1,
            bm0,
            bm1,
            rs,
            gs,
            bs,
            _,
            _,
            _,
        ] = *b;
        Self {
            bits_per_pixel: bpp,
            depth,
            big_endian: be != 0,
            true_colour: tc != 0,
            red_max: u16::from_be_bytes([rm0, rm1]),
            green_max: u16::from_be_bytes([gm0, gm1]),
            blue_max: u16::from_be_bytes([bm0, bm1]),
            red_shift: rs,
            green_shift: gs,
            blue_shift: bs,
        }
    }
}
