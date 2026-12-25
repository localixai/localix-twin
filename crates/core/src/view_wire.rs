//! The messages of a live screen (docs/CONTRACT.md T68), as bytes: each is `length (u32,
//! big-endian: type and body) || type (u8) || body`. What a viewer is sent is written here (a
//! picture's head apart from its bytes, which are never copied to be framed), and what it asks is
//! read from a stream split anywhere. Unknown types are ignored; a body that says nothing is told
//! back to the viewer as refused.

use crate::code::{Code, Failure};
use crate::geometry::to_u32;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::json;

const CONFIG: u8 = 1;
const KEY: u8 = 2;
const DELTA: u8 = 3;
const SAID: u8 = 4;

/// The longest message a viewer may send: a long text pasted, never a stream that lost its place.
const LONGEST: usize = 1 << 20;

/// The length of [`picture_head`]: the frame, the number and the time.
pub const HEAD: usize = 17;

/// What a viewer needs to show the pictures that follow.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// The encoded picture's size.
    pub picture: (u32, u32),
    /// The device's own pixels.
    pub screen: (u32, u32),
    /// The device's pixels a point.
    pub scale: f64,
    /// How round the corners of its glass are, in its own pixels; 0 where it says nothing of them.
    pub corner: u32,
    /// The guest's OS, as the contract spells it.
    pub os: String,
    /// The twin's name.
    pub name: String,
    /// The stream's `avcC` record.
    pub description: Vec<u8>,
}

fn framed(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(5 + body.len());
    out.extend(length(1 + body.len()));
    out.push(kind);
    out.extend_from_slice(body);
    out
}

fn length(n: usize) -> [u8; 4] {
    u32::try_from(n).unwrap_or(u32::MAX).to_be_bytes()
}

/// The codec of an `avcC` record as WebCodecs names it: its profile, limits and level.
fn codec(avcc: &[u8]) -> String {
    let at = |i: usize| avcc.get(i).copied().unwrap_or_default();
    format!("avc1.{:02x}{:02x}{:02x}", at(1), at(2), at(3))
}

impl Config {
    /// The message.
    #[must_use]
    pub fn message(&self) -> Vec<u8> {
        let body = json!({
            "codec": codec(&self.description),
            "width": self.picture.0,
            "height": self.picture.1,
            "screen": { "width": self.screen.0, "height": self.screen.1, "scale": self.scale, "corner": self.corner },
            "os": self.os,
            "name": self.name,
            "description": STANDARD.encode(&self.description),
        });
        framed(CONFIG, body.to_string().as_bytes())
    }
}

/// What goes before the `len` bytes of picture `number`, taken `made` ms after the Unix epoch.
#[must_use]
pub fn picture_head(key: bool, number: u32, made: f64, len: usize) -> [u8; HEAD] {
    let mut out = [0; HEAD];
    let bytes = length(HEAD - 4 + len)
        .into_iter()
        .chain([if key { KEY } else { DELTA }])
        .chain(number.to_be_bytes())
        .chain(made.to_be_bytes());
    for (to, from) in out.iter_mut().zip(bytes) {
        *to = from;
    }
    out
}

/// The last message: the stream ends with the twin.
#[must_use]
pub fn ended(why: &str) -> Vec<u8> {
    said("ended", why)
}

/// An input the device did not take.
#[must_use]
pub fn refused(why: &str) -> Vec<u8> {
    said("refused", why)
}

fn said(kind: &str, why: &str) -> Vec<u8> {
    framed(
        SAID,
        json!({ "kind": kind, "why": why }).to_string().as_bytes(),
    )
}

/// A pointer's phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    /// It touches, or a button goes down.
    Down,
    /// It moves while down.
    Move,
    /// It lifts.
    Up,
    /// It moves with nothing down.
    Hover,
}

/// A pointer: a mouse, or one of several fingers.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Pointer {
    /// Which finger.
    #[serde(default)]
    pub id: i64,
    /// Its phase.
    pub phase: Phase,
    /// Across, 0 to 1.
    pub x: f64,
    /// Down, 0 to 1.
    pub y: f64,
    /// The browser's `MouseEvent.button`.
    #[serde(default)]
    pub button: i64,
}

/// A wheel's turn at a place, in shares of the picture.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Scroll {
    /// Across, 0 to 1.
    pub x: f64,
    /// Down, 0 to 1.
    pub y: f64,
    /// To the right.
    pub dx: f64,
    /// Downwards.
    pub dy: f64,
}

/// A key, as `KeyboardEvent` names it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Press {
    /// Pressed, or released.
    pub down: bool,
    /// The physical key.
    #[serde(default)]
    pub code: String,
    /// What it types.
    #[serde(default)]
    pub key: String,
}

/// A button of the device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Button {
    /// The home screen.
    Home,
    /// Android's back.
    Back,
    /// The programs used last.
    Recents,
    /// The screen off or on.
    Lock,
    /// Louder.
    VolumeUp,
    /// Quieter.
    VolumeDown,
    /// The device turned a quarter.
    Rotate,
}

/// What a viewer does to the device.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    /// A pointer.
    Pointer(Pointer),
    /// A wheel.
    Scroll(Scroll),
    /// A key.
    Press(Press),
    /// Whole text.
    Text(String),
    /// A button of the device.
    Button(Button),
}

/// What a viewer asks of the stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// The most pixels it shows.
    Size(u32, u32),
    /// The last picture it drew.
    Drawn(u32),
    /// It shows nothing for now.
    Pause,
    /// It shows pictures again.
    Resume,
    /// It lost its place.
    KeyFrame,
}

/// One message heard.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    /// Of the stream.
    Ask(Ask),
    /// For the device.
    Input(Input),
    /// Of a known type, but nothing can be made of it: why.
    Bad(String),
    /// Of a type this twin does not know.
    Unknown,
}

#[derive(Deserialize)]
struct Size {
    width: f64,
    height: f64,
}

#[derive(Deserialize)]
struct Drawn {
    number: u32,
}

#[derive(Deserialize)]
struct Text {
    text: String,
}

#[derive(Deserialize)]
struct Pressed {
    name: Button,
}

fn body<'a, T: Deserialize<'a>>(b: &'a [u8], make: impl FnOnce(T) -> Heard) -> Heard {
    match serde_json::from_slice::<T>(b) {
        Ok(v) => make(v),
        Err(e) => Heard::Bad(format!("a message twin cannot read: {e}")),
    }
}

fn heard(kind: u8, b: &[u8]) -> Heard {
    match kind {
        16 => body(b, |s: Size| {
            Heard::Ask(Ask::Size(to_u32(s.width), to_u32(s.height)))
        }),
        17 => body(b, |d: Drawn| Heard::Ask(Ask::Drawn(d.number))),
        18 => Heard::Ask(Ask::Pause),
        19 => Heard::Ask(Ask::Resume),
        20 => Heard::Ask(Ask::KeyFrame),
        21 => body(b, |p| Heard::Input(Input::Pointer(p))),
        22 => body(b, |s| Heard::Input(Input::Scroll(s))),
        23 => body(b, |p| Heard::Input(Input::Press(p))),
        24 => body(b, |t: Text| Heard::Input(Input::Text(t.text))),
        25 => body(b, |p: Pressed| Heard::Input(Input::Button(p.name))),
        _ => Heard::Unknown,
    }
}

/// The first message in `b` and how many bytes it took, or none while it is not whole.
///
/// # Errors
/// `usage` for a length no message has: the stream lost its place and cannot find it again.
pub fn read(b: &[u8]) -> Result<Option<(Heard, usize)>, Failure> {
    let Some((head, rest)) = b.split_first_chunk::<4>() else {
        return Ok(None);
    };
    let n = usize::try_from(u32::from_be_bytes(*head)).unwrap_or(usize::MAX);
    if n == 0 || n > LONGEST {
        return Err(Failure::new(
            Code::Usage,
            format!("a message of {n} bytes: at most {LONGEST}"),
        ));
    }
    Ok(rest
        .get(..n)
        .and_then(<[u8]>::split_first)
        .map(|(k, b)| (heard(*k, b), 4 + n)))
}

#[cfg(test)]
#[path = "view_wire_tests.rs"]
mod tests;
