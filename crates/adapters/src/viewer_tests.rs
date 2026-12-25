//! Tests of one viewer (T68) on a device made of shared memory and this Mac's own encoder: what a
//! viewer hears, when it hears nothing, and what is let go when it looks away or leaves.

use super::Viewer;
use crate::view_device::{Changed, Device, Hands, Shot, Watch};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use twin_core::code::Failure;
use twin_core::view_flow::Flow;
use twin_core::view_wire::{Button, Input};
use twin_vz::Shared;

const SCREEN: (u32, u32) = (320, 640);
const SOON: Duration = Duration::from_secs(20);
/// Long enough for a picture nobody should have made.
const QUIET: Duration = Duration::from_millis(150);

struct Fake {
    changed: Arc<Mutex<Option<Changed>>>,
    did: Mutex<Sender<String>>,
}

struct Seen {
    memory: Shared,
    changed: Arc<Mutex<Option<Changed>>>,
}

struct Doing(Sender<String>);

fn memory() -> Shared {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("twin-viewer-{}-{n}", std::process::id()));
    let memory = Shared::new(&path, 320 * 640 * 4).unwrap();
    std::fs::remove_file(&path).unwrap();
    memory
}

fn hold<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap()
}

fn failed(e: impl std::fmt::Display) -> Failure {
    Failure::usage(e.to_string())
}

impl Device for Fake {
    fn os(&self) -> &'static str {
        "ios"
    }
    fn scale(&self) -> f64 {
        2.0
    }
    fn watch(&self, changed: Changed) -> Result<Box<dyn Watch>, Failure> {
        let memory = memory();
        *hold(&self.changed) = Some(changed);
        Ok(Box::new(Seen {
            memory,
            changed: Arc::clone(&self.changed),
        }))
    }
    fn hands(&self) -> Result<Box<dyn Hands>, Failure> {
        Ok(Box::new(Doing(hold(&self.did).clone())))
    }
}

impl Watch for Seen {
    fn picture(&mut self, _: &Flow) -> Result<Option<Shot>, Failure> {
        let picture = self.memory.picture(SCREEN.0, SCREEN.1).map_err(failed)?;
        Ok(Some(Shot {
            picture,
            screen: SCREEN,
        }))
    }
}

impl Drop for Seen {
    fn drop(&mut self) {
        *self.changed.lock().unwrap() = None;
    }
}

impl Hands for Doing {
    fn act(&mut self, input: Input) -> Result<(), Failure> {
        if input == Input::Button(Button::Back) {
            return Err(Failure::usage("no such button"));
        }
        self.0.send(format!("{input:?}")).map_err(failed)
    }
}

impl Drop for Doing {
    fn drop(&mut self) {
        let _ = self.0.send("let go".into());
    }
}

struct Case {
    viewer: Arc<Viewer>,
    stream: UnixStream,
    changed: Arc<Mutex<Option<Changed>>>,
    did: Receiver<String>,
    ended: Receiver<()>,
}

fn case() -> Case {
    let (ours, theirs) = UnixStream::pair().unwrap();
    let (tx, did) = channel();
    let changed = Arc::default();
    let device = Fake {
        changed: Arc::clone(&changed),
        did: Mutex::new(tx),
    };
    let viewer = Arc::new(Viewer::new(&theirs, "phone", Arc::new(device)).unwrap());
    let (tx, ended) = channel();
    let serving = Arc::clone(&viewer);
    std::thread::Builder::new()
        .spawn(move || {
            serving.serve(theirs).unwrap();
            let _ = tx.send(());
        })
        .unwrap();
    Case {
        viewer,
        stream: ours,
        changed,
        did,
        ended,
    }
}

impl Case {
    fn say(&mut self, kind: u8, body: &str) {
        let n = u32::try_from(body.len() + 1).unwrap().to_be_bytes();
        let whole = [&n[..], &[kind], body.as_bytes()].concat();
        self.stream.write_all(&whole).unwrap();
    }

    /// The next message, or none within `within`.
    fn hear(&mut self, within: Duration) -> Option<(u8, Vec<u8>)> {
        self.stream.set_read_timeout(Some(within)).unwrap();
        let mut n = [0; 4];
        self.stream.read_exact(&mut n).ok()?;
        self.stream.set_read_timeout(Some(SOON)).unwrap();
        let mut m = vec![0; usize::try_from(u32::from_be_bytes(n)).unwrap()];
        self.stream.read_exact(&mut m).unwrap();
        Some((m[0], m[1..].to_vec()))
    }

    fn kind(&mut self) -> u8 {
        self.hear(SOON).unwrap().0
    }

    fn json(&mut self) -> serde_json::Value {
        serde_json::from_slice(&self.hear(SOON).unwrap().1).unwrap()
    }

    fn change(&self) {
        self.changed.lock().unwrap().as_ref().unwrap()(1.0);
    }

    /// Past the config and the first picture, drawn.
    fn begun(mut self) -> Self {
        assert_eq!((self.kind(), self.kind()), (1, 2));
        self.say(17, r#"{"number":1}"#);
        self
    }
}

#[test]
fn it_begins_with_a_config_and_a_key_picture_and_a_still_screen_sends_nothing() {
    let mut c = case();
    let config = c.json();
    assert_eq!(config["screen"]["width"], 320);
    assert_eq!(
        (&config["os"], &config["name"]),
        (&"ios".into(), &"phone".into())
    );
    let (kind, picture) = c.hear(SOON).unwrap();
    assert_eq!((kind, &picture[..4]), (2, &[0, 0, 0, 1][..]));
    c.say(17, r#"{"number":1}"#);
    assert!(c.hear(QUIET).is_none());
    c.change();
    assert_eq!(c.kind(), 3);
}

#[test]
fn two_pictures_are_out_at_most() {
    let mut c = case().begun();
    for _ in 0..2 {
        c.change();
        assert_eq!(c.kind(), 3);
    }
    for _ in 0..5 {
        c.change();
    }
    assert!(c.hear(QUIET).is_none());
    c.say(17, r#"{"number":3}"#);
    assert_eq!(
        c.hear(SOON).unwrap().1[..4],
        [0, 0, 0, 4],
        "one, the newest"
    );
    assert!(c.hear(QUIET).is_none());
}

#[test]
fn a_viewer_that_looks_away_is_not_watched_for() {
    let mut c = case().begun();
    c.say(18, "");
    assert!(c.hear(QUIET).is_none());
    assert!(c.changed.lock().unwrap().is_none(), "the device is let go");
    c.say(19, "");
    assert_eq!(c.kind(), 2, "the same config, so only a key picture");
}

#[test]
fn another_size_is_another_config() {
    let mut c = case().begun();
    c.say(16, r#"{"width":160,"height":900}"#);
    let config = c.json();
    assert_eq!(
        (&config["width"], &config["height"]),
        (&160.into(), &320.into())
    );
    assert_eq!(config["screen"]["height"], 640);
    assert_eq!(c.kind(), 2);
}

#[test]
fn input_is_done_refused_or_let_go() {
    let mut c = case().begun();
    c.say(24, r#"{"text":"a"}"#);
    assert_eq!(c.did.recv_timeout(SOON).unwrap(), r#"Text("a")"#);
    c.say(25, r#"{"name":"back"}"#);
    let said = c.json();
    assert_eq!(
        (&said["kind"], &said["why"]),
        (&"refused".into(), &"no such button".into())
    );
    c.say(21, "{}");
    assert_eq!(c.json()["kind"], "refused");
    drop(c.stream);
    assert_eq!(c.did.recv_timeout(SOON).unwrap(), "let go");
    c.ended.recv_timeout(SOON).unwrap();
}

#[test]
fn the_twins_end_is_the_last_thing_said() {
    let mut c = case().begun();
    c.viewer.end("the twin was stopped");
    let said = c.json();
    assert_eq!(
        (&said["kind"], &said["why"]),
        (&"ended".into(), &"the twin was stopped".into())
    );
    c.ended.recv_timeout(SOON).unwrap();
    assert_eq!(c.stream.read(&mut [0; 8]).unwrap(), 0);
}
