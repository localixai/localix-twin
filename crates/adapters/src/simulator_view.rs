//! An iPhone twin shown live (docs/CONTRACT.md T61, T68): the display's own surface goes to the
//! encoder each time the device says it changed, and a viewer's input goes to its fingers, keys and
//! buttons, turned with the device.

use crate::clock;
use crate::simulator_set;
use crate::view_device::{Changed, Device, Hands, Shot, Watch, on_panel};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use twin_core::code::{Code, Failure};
use twin_core::sim_input::{Action, Phase};
use twin_core::view_flow::Flow;
use twin_core::view_ios::{Do, Ios};
use twin_core::view_wire::Input;
use twin_vz::{Held, Simulator, Touch, Turn};

/// How long a finger is down before it moves: iOS reads one that goes down and is elsewhere at
/// once as a press that carries what it pressed.
const LANDS: Duration = Duration::from_millis(16);
/// How long a button is held, and lies between two presses, for iOS to count them as such.
const PRESS: Duration = Duration::from_millis(80);

fn engine(e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("the simulator: {e}"))
}

/// The device of an iPhone twin.
pub(crate) struct Iphone {
    pub(crate) sim: Arc<Simulator>,
    pub(crate) developer: PathBuf,
    pub(crate) vm: PathBuf,
}

impl Device for Iphone {
    fn os(&self) -> &'static str {
        "ios"
    }

    fn scale(&self) -> f64 {
        self.sim.scale()
    }

    fn watch(&self, changed: Changed) -> Result<Box<dyn Watch>, Failure> {
        let sim = Arc::clone(&self.sim);
        let id = sim.watch(move || changed(clock::unix_ms_f64()));
        Ok(Box::new(Watching { sim, id }))
    }

    fn hands(&self) -> Result<Box<dyn Hands>, Failure> {
        Ok(Box::new(IosHands {
            ios: Ios::default(),
            landed: clock::now(),
            sim: Arc::clone(&self.sim),
            developer: self.developer.clone(),
            vm: self.vm.clone(),
        }))
    }
}

/// A display being watched.
struct Watching {
    sim: Arc<Simulator>,
    id: u64,
}

impl Watch for Watching {
    fn picture(&mut self, _: &Flow) -> Result<Option<Shot>, Failure> {
        let picture = self.sim.picture().map_err(engine)?;
        let screen = picture.size();
        Ok(Some(Shot { picture, screen }))
    }
}

impl Drop for Watching {
    fn drop(&mut self) {
        self.sim.unwatch(self.id);
    }
}

/// One viewer's hands on the device.
struct IosHands {
    ios: Ios,
    /// When a finger last went down.
    landed: Instant,
    sim: Arc<Simulator>,
    developer: PathBuf,
    vm: PathBuf,
}

const fn touch(phase: Phase) -> Touch {
    match phase {
        Phase::Down => Touch::Down,
        Phase::Move => Touch::Move,
        Phase::Up => Touch::Up,
    }
}

impl IosHands {
    fn land(&mut self, phase: Phase) {
        if phase == Phase::Down {
            self.landed = clock::now();
        } else {
            clock::sleep_until(self.landed + LANDS);
        }
    }

    fn all(&mut self, what: Vec<Do>) -> Result<(), Failure> {
        what.into_iter().try_for_each(|d| self.one(d))
    }

    fn one(&mut self, what: Do) -> Result<(), Failure> {
        match what {
            Do::Act(Action::Touch { x, y, phase }) => {
                self.land(phase);
                let (x, y) = on_panel(self.sim.turn(), (x, y));
                self.sim.touch(x, y, touch(phase))
            }
            Do::Pinch { a, b, phase } => {
                self.land(phase);
                let turn = self.sim.turn();
                self.sim
                    .pinch(on_panel(turn, a), on_panel(turn, b), touch(phase))
            }
            Do::Act(Action::Key { usage, down }) => self.sim.key(usage, down),
            Do::Act(Action::Button { code, down }) => self.sim.button(code, down),
            Do::Volume { up, down } => self.sim.volume(up, down),
            Do::Rotate => self.sim.hold(if self.sim.turn() == Turn::None {
                Held::Side
            } else {
                Held::Upright
            }),
            Do::Copy(text) => {
                return simulator_set::copy(&self.developer, &self.vm, &text);
            }
            Do::Pause => {
                clock::sleep_until(clock::now() + PRESS);
                Ok(())
            }
        }
        .map_err(engine)
    }
}

impl Hands for IosHands {
    fn act(&mut self, input: Input) -> Result<(), Failure> {
        let what = self.ios.act(input)?;
        self.all(what)
    }

    fn resting(&self) -> bool {
        self.ios.resting()
    }

    fn rest(&mut self) -> Result<(), Failure> {
        let what = self.ios.rest();
        self.all(what)
    }
}

impl Drop for IosHands {
    fn drop(&mut self) {
        let what = self.ios.leave();
        // Nobody is left to tell.
        let _ = self.all(what);
    }
}
