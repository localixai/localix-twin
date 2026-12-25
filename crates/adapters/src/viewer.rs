//! One viewer of a live screen (docs/CONTRACT.md T68), served by the twin's runner over a stream of
//! its own: a thread hears what it says, one makes the pictures the core says are due
//! (`view_flow`) as the device's changes come, one does its input to the device, so neither ever
//! waits for the other. The encoder and the watch on the device are the viewer's own and end with
//! it, or while it looks away.

use crate::clock;
use crate::phone_control::Once;
use crate::view_device::{self, Changed, Device, Shot, Watch};
use std::io::{IoSlice, Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::mpsc::channel;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_core::view_flow::Flow;
use twin_core::view_wire::{self, Ask, Config, Heard, Input};
use twin_vz::{Encoded, LiveEncoder};

/// Bytes read from a viewer at once.
const CHUNK: usize = 16 << 10;

/// What the viewer's threads share.
struct State {
    flow: Flow,
    /// When the screen last changed.
    made: f64,
    ended: bool,
}

/// The way to the viewer: whole messages, one at a time.
struct Out {
    stream: UnixStream,
    /// Which encoder's pictures go out: one replaced says nothing more.
    encoder: u32,
    /// The last config sent.
    config: Option<Config>,
}

/// One viewer.
pub struct Viewer {
    state: Mutex<State>,
    news: Condvar,
    out: Mutex<Out>,
    name: String,
    device: Arc<dyn Device>,
    /// It is served no more, and holds nothing.
    left: Once,
}

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn gone(e: &std::io::Error) -> Failure {
    Failure::new(Code::Unreachable, format!("the viewer is gone: {e}"))
}

impl Out {
    fn send(&mut self, head: &[u8], body: &[u8]) -> std::io::Result<()> {
        let mut parts = [IoSlice::new(head), IoSlice::new(body)];
        let mut parts = &mut parts[..];
        // What an empty part leaves behind is no message half sent.
        IoSlice::advance_slices(&mut parts, 0);
        while !parts.is_empty() {
            match self.stream.write_vectored(parts) {
                Ok(0) => return Err(std::io::ErrorKind::WriteZero.into()),
                Ok(n) => IoSlice::advance_slices(&mut parts, n),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

impl Viewer {
    /// A viewer of twin `name`'s `device` on `stream`.
    ///
    /// # Errors
    /// When the stream has no second handle.
    pub fn new(stream: &UnixStream, name: &str, device: Arc<dyn Device>) -> Result<Self, Failure> {
        Ok(Self {
            state: Mutex::new(State {
                flow: Flow::default(),
                made: clock::unix_ms_f64(),
                ended: false,
            }),
            news: Condvar::new(),
            out: Mutex::new(Out {
                stream: stream.try_clone().map_err(|e| gone(&e))?,
                encoder: 0,
                config: None,
            }),
            name: name.to_owned(),
            device,
            left: Once::default(),
        })
    }

    /// Serves it until it leaves, the device ends or [`Viewer::end`].
    ///
    /// # Errors
    /// Why, when it was neither the viewer nor the twin that ended it.
    pub fn serve(self: &Arc<Self>, stream: UnixStream) -> Result<(), Failure> {
        let (tx, rx) = channel::<Input>();
        let me = Arc::clone(self);
        let hands = start("view-hands", move || {
            twin_vz::prompt();
            view_device::act(&*me.device, &rx, |e| me.refuse(e));
        })?;
        let me = Arc::clone(self);
        let hears = start("view-hears", move || {
            if let Err(e) = me.hear(stream, |input| drop(tx.send(input))) {
                me.refuse(&e);
            }
            me.stop();
        })?;
        let shown = self.show();
        if let Err(e) = &shown {
            self.end(&e.message);
        }
        self.stop();
        let _ = held(&self.out).stream.shutdown(std::net::Shutdown::Both);
        let _ = hears.join();
        let _ = hands.join();
        self.left.set();
        shown
    }

    /// Waits up to `within` for it to be served no more.
    pub fn wait_left(&self, within: Duration) {
        self.left.wait(within);
    }

    fn stop(&self) {
        held(&self.state).ended = true;
        self.news.notify_all();
    }

    /// Says the stream ends, and why, then ends it.
    pub fn end(&self, why: &str) {
        let mut out = held(&self.out);
        // Its encoder's pictures would come after the last word.
        out.encoder = out.encoder.wrapping_add(1);
        let _ = out.send(&view_wire::ended(why), &[]);
        drop(out);
        self.stop();
    }

    fn refuse(&self, why: &Failure) {
        let _ = held(&self.out).send(&view_wire::refused(&why.message), &[]);
    }

    /// Reads what the viewer says until it leaves; its input goes to `input`.
    fn hear(&self, mut from: UnixStream, input: impl Fn(Input)) -> Result<(), Failure> {
        let (mut buf, mut chunk) = (Vec::new(), vec![0u8; CHUNK]);
        loop {
            let n = match from.read(&mut chunk) {
                Ok(0) => return Ok(()),
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                // It left without a word, as a killed program does.
                Err(_) => return Ok(()),
            };
            buf.extend_from_slice(chunk.get(..n).unwrap_or_default());
            let mut at = 0;
            while let Some((heard, used)) = view_wire::read(buf.get(at..).unwrap_or_default())? {
                at += used;
                match heard {
                    Heard::Ask(ask) => {
                        let mut s = held(&self.state);
                        s.flow.ask(ask);
                        // A picture asked for is taken now, however long the screen stood still.
                        if !matches!(ask, Ask::Drawn(_)) {
                            s.made = clock::unix_ms_f64();
                        }
                        drop(s);
                        self.news.notify_all();
                    }
                    Heard::Input(i) => input(i),
                    Heard::Bad(why) => self.refuse(&Failure::usage(why)),
                    Heard::Unknown => {}
                }
            }
            buf.drain(..at);
        }
    }

    /// Makes the pictures that are due until the viewer is gone.
    fn show(self: &Arc<Self>) -> Result<(), Failure> {
        twin_vz::prompt();
        let mut watch: Option<Box<dyn Watch>> = None;
        let mut encoder: Option<(LiveEncoder, (u32, u32))> = None;
        let mut failed = false;
        loop {
            let (take, made, flow) = {
                let mut s = held(&self.state);
                loop {
                    if s.ended {
                        return Ok(());
                    }
                    if s.flow.paused() && watch.is_some() {
                        break (None, 0.0, None);
                    }
                    if let Some(t) = s.flow.take() {
                        break (Some(t), s.made, Some(s.flow.clone()));
                    }
                    s = self.news.wait(s).unwrap_or_else(PoisonError::into_inner);
                }
            };
            let (Some(take), Some(flow)) = (take, flow) else {
                // Let go of with nothing held: the device may be saying something changed.
                (watch, encoder) = (None, None);
                continue;
            };
            let eye = match &mut watch {
                Some(w) => w,
                none => none.insert(self.device.watch(self.told())?),
            };
            let Some(shot) = eye.picture(&flow)? else {
                held(&self.state).flow.waits(take);
                continue;
            };
            let size = flow.fit(shot.picture.size());
            let known = encoder
                .as_ref()
                .is_some_and(|(e, of)| e.makes(size, shot.picture.colours) && *of == shot.screen);
            if !known {
                // The last one is let go before the next is made: the hardware holds few.
                let _ = encoder.take();
                encoder = Some((self.encoder(size, &shot)?, shot.screen));
            }
            let Some((enc, _)) = &mut encoder else {
                continue;
            };
            let key = take.key || !known;
            match enc.encode(&shot.picture, take.number, made, key) {
                Ok(()) => failed = false,
                // An encoder the system took away (the Mac slept) is replaced, once.
                Err(_) if !failed => {
                    failed = true;
                    encoder = None;
                    let mut s = held(&self.state);
                    s.flow.dropped(take.number);
                    s.flow.anew();
                }
                Err(e) => return Err(Failure::new(Code::Engine, e.to_string())),
            }
        }
    }

    /// What the device calls when its screen changed.
    fn told(self: &Arc<Self>) -> Changed {
        let me = Arc::downgrade(self);
        Arc::new(move |made| {
            if let Some(me) = me.upgrade() {
                let mut s = held(&me.state);
                s.flow.changed();
                s.made = made;
                drop(s);
                me.news.notify_all();
            }
        })
    }

    /// An encoder of `size` whose pictures go to the viewer, and no earlier one's any more.
    fn encoder(self: &Arc<Self>, size: (u32, u32), shot: &Shot) -> Result<LiveEncoder, Failure> {
        let mut out = held(&self.out);
        out.encoder = out.encoder.wrapping_add(1);
        let mine = out.encoder;
        drop(out);
        let config = Config {
            picture: size,
            screen: shot.screen,
            scale: self.device.scale(),
            corner: self.device.corner(),
            os: self.device.os().to_owned(),
            name: self.name.clone(),
            description: Vec::new(),
        };
        let me = Arc::downgrade(self);
        LiveEncoder::new(
            size,
            shot.picture.colours,
            Arc::new(move |encoded| {
                if let Some(me) = me.upgrade() {
                    me.encoded(encoded, mine, &config);
                }
            }),
        )
        .map_err(|e| Failure::new(Code::Engine, e.to_string()))
    }

    /// Sends what encoder `mine` made, behind a config where the viewer has another.
    fn encoded(&self, encoded: Encoded<'_>, mine: u32, config: &Config) {
        match encoded {
            Encoded::Dropped { number } => {
                held(&self.state).flow.dropped(number);
                self.news.notify_all();
            }
            Encoded::Picture {
                number,
                made,
                description,
                bytes,
            } => {
                let mut out = held(&self.out);
                if out.encoder != mine {
                    return;
                }
                let key = description.is_some();
                let mut sent = Ok(());
                if let Some(description) = description {
                    let config = Config {
                        description,
                        ..config.clone()
                    };
                    if out.config.as_ref() != Some(&config) {
                        sent = out.send(&config.message(), &[]);
                        out.config = Some(config);
                    }
                }
                let head = view_wire::picture_head(key, number, made, bytes.len());
                let sent = sent.and_then(|()| out.send(&head, bytes));
                drop(out);
                if sent.is_err() {
                    self.stop();
                }
            }
        }
    }
}

fn start(
    name: &str,
    f: impl FnOnce() + Send + 'static,
) -> Result<std::thread::JoinHandle<()>, Failure> {
    std::thread::Builder::new()
        .name(name.into())
        .spawn(f)
        .map_err(|e| Failure::new(Code::Engine, format!("cannot start {name}: {e}")))
}

// What they run is the Mac's own.
#[cfg(test)]
#[cfg(target_os = "macos")]
#[path = "viewer_tests.rs"]
mod tests;
