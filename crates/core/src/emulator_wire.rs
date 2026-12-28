//! The Android emulator's control service as twin speaks it (docs/CONTRACT.md T60): the method
//! paths, the messages written for its screen and input, its images read, and the translation of
//! the screen protocol's input (RFB pointer masks and X11 keysyms) into its touches, wheel turns
//! and keys. The emulator's messages are `emulator_controller.proto` in the Android SDK.

use crate::code::{Code, Failure};
use crate::proto::{Field, Writer, fields};

/// The service's path prefix.
pub const SERVICE: &str = "/android.emulation.control.EmulatorController/";

/// Why the emulator gave up, where a line of its log says that it did.
#[must_use]
pub fn fatal(line: &str) -> Option<&str> {
    let (mark, why) = line.split_once('|')?;
    (mark.trim() == "FATAL").then_some(why.trim())
}

/// `ImageFormat.format`: three bytes a pixel, red first, rows top down.
const RGB888: u64 = 2;

/// An `ImageFormat` asking for RGB888 at the screen's own size.
#[must_use]
pub fn image_format() -> Vec<u8> {
    Writer::new().uint(1, RGB888).finish()
}

/// `ImageFormat.format`: four bytes a pixel, red first, rows top down.
const RGBA8888: u64 = 1;
/// `ImageTransport.channel`: into a file the emulator maps.
const MMAP: u64 = 1;

/// An `ImageFormat` asking for pictures at most `width` by `height`, written into the file at
/// `path`, which holds that many RGBA pixels (T68).
#[must_use]
pub fn shared_format(path: &str, width: u32, height: u32) -> Vec<u8> {
    let transport = Writer::new()
        .uint(1, MMAP)
        .bytes(2, format!("file://{path}").as_bytes());
    Writer::new()
        .uint(1, RGBA8888)
        .uint(3, u64::from(width))
        .uint(4, u64::from(height))
        .message(6, &transport)
        .finish()
}

/// The size to ask for so that a `screen` comes no larger than `most` and with both sides even, as
/// the encoder takes them without another scaling: the emulator keeps the shape and rounds down.
#[must_use]
pub fn even_size(screen: (u32, u32), most: (u32, u32)) -> (u32, u32) {
    let (w, h) = (u64::from(screen.0.max(1)), u64::from(screen.1));
    let whole = |v: u64| u32::try_from(v).unwrap_or(u32::MAX);
    let mut wide = most.0 & !1;
    while wide >= 2 {
        let high = u64::from(wide) * h;
        if (high / w).is_multiple_of(2) && high / w <= u64::from(most.1) {
            return (wide, whole(high.div_ceil(w)));
        }
        wide -= 2;
    }
    most
}

/// What a message says of a picture written into shared memory.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shared {
    /// Its size, upright; empty while the display is off.
    pub size: (u32, u32),
    /// How many quarters clockwise the device is turned.
    pub quarters: u8,
    /// When the device drew it, in ms since the Unix epoch.
    pub made: f64,
}

/// Reads an `Image` whose pixels went into shared memory.
///
/// # Errors
/// `engine` for bytes that are no image.
pub fn shared(b: &[u8]) -> Result<Shared, Failure> {
    let mut out = Shared {
        size: (0, 0),
        quarters: 0,
        made: 0.0,
    };
    let side = |v: u64| u32::try_from(v).map_err(|e| bad(&format!("a size: {e}")));
    for f in fields(b)? {
        match f {
            Field::Bytes(1, format) => {
                for g in fields(format)? {
                    match g {
                        Field::Bytes(2, rotation) => {
                            out.quarters = fields(rotation)?
                                .iter()
                                .find_map(|r| match r {
                                    Field::Uint(1, q) => u8::try_from(q % 4).ok(),
                                    Field::Uint(..) | Field::Bytes(..) | Field::Fixed(_) => None,
                                })
                                .unwrap_or(0);
                        }
                        Field::Uint(3, w) => out.size.0 = side(w)?,
                        Field::Uint(4, h) => out.size.1 = side(h)?,
                        Field::Uint(..) | Field::Bytes(..) | Field::Fixed(_) => {}
                    }
                }
            }
            Field::Uint(6, us) => {
                // Microseconds since the epoch fit a double's whole numbers until the year 2255.
                let (high, low) = (us >> 32, us & u64::from(u32::MAX));
                let part = |v: u64| f64::from(u32::try_from(v).unwrap_or(u32::MAX));
                out.made = (part(high) * 4_294_967_296.0 + part(low)) / 1000.0;
            }
            Field::Uint(..) | Field::Bytes(..) | Field::Fixed(_) => {}
        }
    }
    Ok(out)
}

/// One screen image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image<'a> {
    /// Its width.
    pub width: u32,
    /// Its height.
    pub height: u32,
    /// Its pixels, RGB888, rows top down.
    pub rgb: &'a [u8],
}

fn bad(what: &str) -> Failure {
    Failure::new(Code::Engine, format!("the emulator sent {what}"))
}

/// Reads an `Image`.
///
/// # Errors
/// `engine` for bytes that are not an image of its declared size.
pub fn image(b: &[u8]) -> Result<Image<'_>, Failure> {
    let (mut width, mut height, mut rgb) = (0u64, 0u64, None);
    for f in fields(b)? {
        match f {
            Field::Bytes(1, format) => {
                for g in fields(format)? {
                    match g {
                        Field::Uint(3, w) => width = w,
                        Field::Uint(4, h) => height = h,
                        Field::Uint(..) | Field::Bytes(..) | Field::Fixed(_) => {}
                    }
                }
            }
            Field::Bytes(4, pixels) => rgb = Some(pixels),
            Field::Uint(..) | Field::Bytes(..) | Field::Fixed(_) => {}
        }
    }
    let size = |v: u64| u32::try_from(v).map_err(|e| bad(&format!("a size: {e}")));
    let (width, height) = (size(width)?, size(height)?);
    let rgb = rgb.ok_or_else(|| bad("an image without pixels"))?;
    if width == 0 || rgb.len() as u64 != u64::from(width) * u64::from(height) * 3 {
        return Err(bad(&format!(
            "{} bytes for a {width}x{height} image",
            rgb.len()
        )));
    }
    Ok(Image { width, height, rgb })
}

/// The method that puts text on the device's clipboard, and its message.
#[must_use]
pub fn clipboard(text: &str) -> (&'static str, Vec<u8>) {
    (
        "setClipboard",
        Writer::new().bytes(1, text.as_bytes()).finish(),
    )
}

/// The method that turns the device, and its message: on its side, or upright.
#[must_use]
pub fn hold(side: bool) -> (&'static str, Vec<u8>) {
    // The device's own model of how it is held: degrees about x, y and z.
    let degrees = [0.0, 0.0, if side { 90.0f32 } else { 0.0 }];
    let packed: Vec<u8> = degrees.iter().flat_map(|d| d.to_le_bytes()).collect();
    let value = Writer::new().bytes(1, &packed);
    (
        "setPhysicalModel",
        Writer::new().uint(1, 1).message(3, &value).finish(),
    )
}

/// One finger's state: where, and whether it touches.
fn touch(x: u16, y: u16, down: bool) -> Vec<u8> {
    let finger = Writer::new()
        .int(1, i32::from(x))
        .int(2, i32::from(y))
        .uint(4, u64::from(down));
    Writer::new().message(1, &finger).finish()
}

/// A wheel turn; 120 is one notch.
fn wheel(dx: i32, dy: i32) -> Vec<u8> {
    Writer::new().int(1, dx).int(2, dy).finish()
}

/// A key by its name in the web's `KeyboardEvent.key`, down or up.
fn key(name: &str, down: bool) -> Vec<u8> {
    Writer::new()
        .uint(2, u64::from(!down))
        .bytes(4, name.as_bytes())
        .finish()
}

/// Text committed as typed.
fn text(t: &str) -> Vec<u8> {
    Writer::new().bytes(5, t.as_bytes()).finish()
}

/// The streaming method all input goes through, one `InputEvent` a message.
pub const INPUT: &str = "streamInputEvent";

/// The streaming method frames come from, one `Image` each time the screen changes.
pub const FRAMES: &str = "streamScreenshot";

/// An `InputEvent` carrying a keyboard event.
fn input_key(m: &[u8]) -> Vec<u8> {
    Writer::new().bytes(1, m).finish()
}

/// An `InputEvent` carrying a touch event.
fn input_touch(m: &[u8]) -> Vec<u8> {
    Writer::new().bytes(2, m).finish()
}

/// An `InputEvent` carrying a wheel event.
fn input_wheel(m: &[u8]) -> Vec<u8> {
    Writer::new().bytes(6, m).finish()
}

/// An `InputEvent` of finger `id` at `x`, `y`, touching or lifted.
#[must_use]
pub fn finger(id: i32, x: i32, y: i32, down: bool) -> Vec<u8> {
    let finger = Writer::new()
        .int(1, x)
        .int(2, y)
        .int(3, id)
        .uint(4, u64::from(down));
    input_touch(&Writer::new().message(1, &finger).finish())
}

/// An `InputEvent` of the key named `name` in the web's `KeyboardEvent.key`, down or up.
#[must_use]
pub fn web_key(name: &str, down: bool) -> Vec<u8> {
    input_key(&key(name, down))
}

/// The left button's bit in an RFB pointer mask; 8, 16, 32 and 64 are wheel up, down, left, right.
const LEFT: u8 = 1;

/// The screen protocol's pointer as a finger: what was held, so a mask becomes touches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pointer {
    held: bool,
}

impl Pointer {
    /// The `InputEvent`s one pointer event makes: the finger down, moved or lifted with the left
    /// button, a wheel notch for each wheel bit; a move with nothing held makes none (a touch
    /// screen has no hover).
    pub fn event(&mut self, mask: u8, x: u16, y: u16) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        let down = mask & LEFT != 0;
        if down || self.held {
            out.push(input_touch(&touch(x, y, down)));
        }
        self.held = down;
        let notch = 120;
        for (bit, dx, dy) in [
            (8, 0, notch),
            (16, 0, -notch),
            (32, notch, 0),
            (64, -notch, 0),
        ] {
            if mask & bit != 0 {
                out.push(input_wheel(&wheel(dx, dy)));
            }
        }
        out
    }
}

/// A key event as an `InputEvent`: named keys by their web name, a character by itself, a
/// character no key types as committed text; a keysym with no Android meaning makes none.
#[must_use]
pub fn key_event(down: bool, sym: u32) -> Option<Vec<u8>> {
    if let Some(name) = named(sym) {
        return Some(input_key(&key(name, down)));
    }
    let ch = match sym {
        0x20..=0x7e | 0xa0..=0xff => char::from_u32(sym),
        0x0100_0000.. => char::from_u32(sym - 0x0100_0000),
        _ => None,
    }?;
    if ch.is_ascii() {
        let mut buf = [0u8; 4];
        return Some(input_key(&key(ch.encode_utf8(&mut buf), down)));
    }
    down.then(|| input_key(&text(&ch.to_string())))
}

/// The web name of a keysym that is not a character.
fn named(sym: u32) -> Option<&'static str> {
    Some(match sym {
        0xff0d => "Enter",
        0xff08 => "Backspace",
        0xff09 => "Tab",
        0xff1b => "Escape",
        0xffff => "Delete",
        0xff51 => "ArrowLeft",
        0xff52 => "ArrowUp",
        0xff53 => "ArrowRight",
        0xff54 => "ArrowDown",
        0xff50 => "Home",
        0xff57 => "End",
        0xff55 => "PageUp",
        0xff56 => "PageDown",
        0xff67 => "ContextMenu",
        0xffe1 | 0xffe2 => "Shift",
        0xffe3 | 0xffe4 => "Control",
        0xffe9 | 0xffea => "Alt",
        0xffe7 | 0xffe8 | 0xffeb | 0xffec => "Meta",
        0x1008_ff26 => "GoBack",
        0x1008_ff18 => "GoHome",
        0x1008_ff2a => "Power",
        0xffbe..=0xffc9 => return FN.get(usize::try_from(sym - 0xffbe).ok()?).copied(),
        _ => return None,
    })
}

const FN: [&str; 12] = [
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
];

#[cfg(test)]
#[path = "emulator_wire_tests.rs"]
mod tests;
