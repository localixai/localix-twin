//! Tests of a command whose input the device refuses half way (T34, T48, T60, T61): it fails, and
//! nothing of it goes on in a new session.

use super::LEFT;
use crate::screen_bridge::{Bridge, Controls, Screen, serve};
use crate::twins::{Space, Twins};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use twin_core::code::{Code, Failure};
use twin_core::keys::{ANDROID_SCREEN, IOS_SCREEN};
use twin_core::record::Os;
use twin_core::steps;

const NAME: &str = "phone";

/// One input event as the device was given it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Input {
    Key(bool, u32),
    Pointer(u8),
}

/// A device that refuses one event and takes every other, from whichever client it comes.
#[derive(Default)]
struct Device {
    given: Mutex<Vec<Input>>,
    refuses: usize,
}

struct Hands(Arc<Device>);

impl Hands {
    fn give(&self, input: Input) -> Result<(), Failure> {
        let mut given = (self.0.given.lock()).unwrap_or_else(PoisonError::into_inner);
        given.push(input);
        if given.len() == self.0.refuses {
            return Err(Failure::new(Code::Engine, "the device did not take it"));
        }
        Ok(())
    }
}

impl Controls for Hands {
    fn key(&mut self, down: bool, sym: u32) -> Result<(), Failure> {
        self.give(Input::Key(down, sym))
    }

    fn pointer(&mut self, mask: u8, _: u16, _: u16, _: (u16, u16)) -> Result<(), Failure> {
        self.give(Input::Pointer(mask))
    }
}

/// A home with one twin whose device refuses its `refuses`th event, gone with the value.
struct Phone {
    home: PathBuf,
    twins: Twins,
    device: Arc<Device>,
}

impl Drop for Phone {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

impl Phone {
    fn new(test: &str, name: &'static str, refuses: usize) -> Self {
        let home = std::env::temp_dir().join(format!("twin-refused-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let device = Arc::new(Device {
            refuses,
            ..Device::default()
        });
        let screen = Arc::new(Screen::default());
        screen.set(64, 64, vec![7; 64 * 64 * 4]);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("vnc://:secret12@{}", listener.local_addr().unwrap());
        let hands = Arc::clone(&device);
        let bridge = Arc::new(Bridge {
            screen,
            controls: Box::new(move || Box::new(Hands(Arc::clone(&hands)))),
            password: "secret12".to_owned(),
            name,
        });
        crate::emulator_boot::go("test-screen", move || serve(&listener, &bridge));
        let twins = Twins::new(home.clone());
        twins.attach(NAME, &url, None, Os::Linux).unwrap();
        Self {
            home,
            twins,
            device,
        }
    }

    fn given(&self) -> Vec<Input> {
        self.device.given.lock().unwrap().clone()
    }
}

#[test]
fn paced_text_ends_at_a_key_the_device_refused() {
    let mut p = Phone::new("paced", ANDROID_SCREEN, 3);
    let failed = p.twins.type_paced(NAME, "abcdef", 20).unwrap_err();
    assert_eq!(failed.code, Code::Unreachable);
    assert_eq!(p.given().len(), 3, "nothing after the refused key");
    p.twins.type_paced(NAME, "g", 20).unwrap();
    assert_eq!(p.given().len(), 5, "the next command has a new session");
}

#[test]
fn text_whose_last_key_is_refused_was_not_typed() {
    let mut p = Phone::new("last", ANDROID_SCREEN, 4);
    let failed = p.twins.type_text(NAME, "ab").unwrap_err();
    assert_eq!(failed.code, Code::Unreachable);
}

#[test]
fn a_drag_whose_carry_is_refused_does_not_go_on() {
    let mut p = Phone::new("drag", IOS_SCREEN, 0);
    p.twins
        .drag_gliding(NAME, (32.0, 32.0), (8.0, 8.0), Space::Screen, 200)
        .unwrap();
    let whole = p.given();
    let press = whole
        .iter()
        .position(|e| *e == Input::Pointer(LEFT))
        .unwrap();

    let mut p = Phone::new("drag-refused", IOS_SCREEN, press + 3);
    let failed = p
        .twins
        .drag_gliding(NAME, (32.0, 32.0), (8.0, 8.0), Space::Screen, 200)
        .unwrap_err();
    assert_eq!(failed.code, Code::Unreachable);
    assert_eq!(p.given(), whole.get(..press + 3).unwrap());
}

#[test]
fn steps_stop_when_an_earlier_one_was_refused() {
    let mut p = Phone::new("steps", IOS_SCREEN, 1);
    let list = steps::parse(r#"[{"key":"a"},{"pause":300},{"key":"b"}]"#).unwrap();
    let failed = p.twins.run_steps(NAME, &list).err().unwrap();
    assert_eq!(failed.code, Code::Unreachable);
    assert!(
        failed
            .message
            .starts_with("step 2 failed after 2 done: the screen"),
        "{}",
        failed.message
    );
    assert!(!p.given().contains(&Input::Key(true, u32::from(b'b'))));
    p.twins.key(NAME, "b").unwrap();
}

/// What the site's commands page says of `twin do`: the shape of every step is read before the
/// first runs, a key's name and a rate only when their step comes.
#[test]
fn an_unknown_key_or_rate_is_found_at_its_step() {
    for wrong in [r#"{"key":"cmd+foo"}"#, r#"{"type":"a","cps":0}"#] {
        let mut p = Phone::new("at-its-step", IOS_SCREEN, 0);
        let list = steps::parse(&format!(r#"[{{"key":"a"}},{wrong}]"#)).unwrap();
        let failed = p.twins.run_steps(NAME, &list).err().unwrap();
        assert_eq!(failed.code, Code::Usage, "{wrong}");
        assert!(
            failed.message.starts_with("step 1 failed after 1 done"),
            "{wrong}: {}",
            failed.message
        );
    }
}
