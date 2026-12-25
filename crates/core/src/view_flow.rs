//! Which picture of a live screen is made next, and when (docs/CONTRACT.md T68): the present, never
//! a queue. A change is only a mark that the screen is newer than the last picture; at most [`OUT`]
//! pictures are out at once, and whatever changed meanwhile is one newer picture once there is
//! room. No clock and no I/O: the runner tells it what happened and does what it says.

use crate::view_wire::Ask;

/// How many pictures may be out: given to the encoder and not said to be drawn.
pub const OUT: usize = 2;

/// The longest side the hardware encoder takes.
const LONGEST: u32 = 4096;
/// The most 16x16 blocks a picture of H.264's level 5.2 has.
const BLOCKS: u64 = 36_864;
/// The shortest side the hardware encoder takes.
const SHORTEST: u32 = 64;

/// The next picture to make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Take {
    /// Its number.
    pub number: u32,
    /// Whether it decodes by itself.
    pub key: bool,
}

/// One viewer's stream.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flow {
    /// The most pixels the viewer shows, once it said.
    size: Option<(u32, u32)>,
    paused: bool,
    /// The screen is newer than the last picture made of it.
    changed: bool,
    /// The next picture has to decode by itself.
    key: bool,
    last: u32,
    out: Vec<u32>,
}

impl Default for Flow {
    /// A viewer that has seen nothing: its first picture is due.
    fn default() -> Self {
        Self {
            size: None,
            paused: false,
            changed: true,
            key: true,
            last: 0,
            out: Vec::with_capacity(OUT),
        }
    }
}

impl Flow {
    /// The device says its screen changed.
    pub const fn changed(&mut self) {
        self.changed = true;
    }

    /// The viewer says what it needs.
    pub fn ask(&mut self, ask: Ask) {
        match ask {
            Ask::Size(w, h) if w == 0 || h == 0 || self.size == Some((w, h)) => {}
            Ask::Size(w, h) => {
                self.size = Some((w, h));
                self.changed = true;
            }
            Ask::Drawn(number) => self.out.retain(|n| *n > number),
            Ask::Pause => self.paused = true,
            // A viewer that looked away, or lost its place, may never say what became of the
            // pictures out: they no longer count, or no other would come.
            Ask::Resume | Ask::KeyFrame => {
                self.paused &= ask == Ask::KeyFrame;
                self.out.clear();
                self.anew();
            }
        }
    }

    /// The next picture has to decode by itself, and is due whether the screen changed or not: the
    /// viewer needs it, or the encoder is a new one.
    pub const fn anew(&mut self) {
        self.key = true;
        self.changed = true;
    }

    /// The device has no picture for `take` yet, and says so when it has: nothing is made until then.
    pub fn waits(&mut self, take: Take) {
        self.out.retain(|n| *n != take.number);
        // Nobody has seen its number, so the picture that comes has it.
        self.last = take.number.wrapping_sub(1);
        self.key |= take.key;
    }

    /// The encoder let picture `number` go: the screen still waits to be shown.
    pub fn dropped(&mut self, number: u32) {
        self.out.retain(|n| *n != number);
        self.changed = true;
    }

    /// Whether the viewer looks away.
    #[must_use]
    pub const fn paused(&self) -> bool {
        self.paused
    }

    /// The picture to make now, if one is due and there is room for it.
    pub fn take(&mut self) -> Option<Take> {
        if self.paused || !self.changed || self.out.len() >= OUT {
            return None;
        }
        self.last = self.last.wrapping_add(1);
        self.out.push(self.last);
        let key = self.key;
        (self.changed, self.key) = (false, false);
        Some(Take {
            number: self.last,
            key,
        })
    }

    /// The size a `screen` is encoded at for this viewer: its own shape, within what the viewer
    /// shows and the encoder takes, never enlarged, both sides even.
    #[must_use]
    pub fn fit(&self, screen: (u32, u32)) -> (u32, u32) {
        let (w, h) = (screen.0.max(1), screen.1.max(1));
        let (most_w, most_h) = self.size.unwrap_or(screen);
        // As a fraction of the width, `num / w`: whole numbers, so the same sizes always agree.
        let within = |most_w: u32, most_h: u32| {
            let by_height = u64::from(most_h) * u64::from(w) / u64::from(h);
            u64::from(most_w).min(by_height)
        };
        let mut wide = within(most_w.min(w).min(LONGEST), most_h.min(h).min(LONGEST));
        let blocks = u64::from(w).div_ceil(16) * u64::from(h).div_ceil(16);
        if blocks > BLOCKS {
            let most = (BLOCKS * 256 * u64::from(w) / u64::from(h)).isqrt();
            wide = wide.min(most);
        }
        // A tab dragged almost shut still gets a picture the encoder can make.
        let least = u64::from(SHORTEST.min(w.min(h)));
        wide = wide.max(least * u64::from(w) / u64::from(w.min(h)));
        let high = wide * u64::from(h) / u64::from(w);
        (even(wide), even(high))
    }
}

fn even(v: u64) -> u32 {
    (u32::try_from(v).unwrap_or(LONGEST) & !1).max(2)
}

#[cfg(test)]
#[path = "view_flow_tests.rs"]
mod tests;
