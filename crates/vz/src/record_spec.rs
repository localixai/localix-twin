//! What a recording of the main display is asked for and what it gives back (T49, T50), on any OS;
//! the capture itself is macOS's (`record`), elsewhere it says it cannot.

/// The codec the video is encoded with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    /// H.264, played everywhere.
    H264,
    /// HEVC, about half the bytes for the same picture.
    Hevc,
}

/// How to record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordSpec {
    /// Frames a second at most, 1 to 120.
    pub fps: u32,
    /// Whether the cursor is drawn.
    pub cursor: bool,
    /// The codec.
    pub codec: Codec,
    /// Whether a ring is drawn where a button goes down.
    pub clicks: bool,
}

/// What the sink hears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece<'a> {
    /// The first frame was written: the video's time starts now. Heard once, before any bytes.
    First,
    /// The fragmented MP4's next bytes; the first of them hold its header.
    Bytes(&'a [u8]),
}

/// Hears the recording as it goes: when its first frame is written, then the fragmented MP4's
/// bytes in order, as the encoder makes them. Called on the capture's and the encoder's threads,
/// one call at a time.
pub type Sink = Box<dyn FnMut(Piece<'_>) + Send>;

/// What a finished recording held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordStats {
    /// Frames written.
    pub frames: u64,
    /// From the first frame to the last, by their own times.
    pub ms: u64,
    /// The video's width in pixels.
    pub width: u32,
    /// Its height.
    pub height: u32,
}

/// A film of a recording through a moving camera (T51).
#[derive(Clone, Debug, PartialEq)]
pub struct Film {
    /// The recording.
    pub input: std::path::PathBuf,
    /// Where the film goes; it must not exist yet.
    pub output: std::path::PathBuf,
    /// The film's size in pixels.
    pub size: (u32, u32),
    /// The recording's size the crops are measured in.
    pub video: (u32, u32),
    /// The crops' frames a second: crop `i` is the camera at `i / fps` seconds.
    pub fps: u32,
    /// HEVC instead of H.264.
    pub hevc: bool,
    /// Where the camera is on each frame: x, y, width, height from the top left.
    pub crops: Vec<[f64; 4]>,
    /// The parts of the recording the film is made of, in order, ms from its start; crop `i` is
    /// the camera at `i / fps` seconds of the film, these parts played one after another.
    pub keep: Vec<(f64, f64)>,
}

/// A frame: `width`×`height` pixels of red, green, blue, row after row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Still {
    /// Pixels across.
    pub width: usize,
    /// Pixels down.
    pub height: usize,
    /// Three bytes a pixel.
    pub rgb: Vec<u8>,
}
