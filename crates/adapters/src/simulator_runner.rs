//! A `simulator` twin's runner (`twin run <name>`, docs/CONTRACT.md T61): it boots the twin's iOS
//! Simulator device, reads its display each time it changes, serves it as the twin's screen
//! (`screen_bridge`), records the run's endpoints and lives until `down` asks it to stop through
//! the control socket in the twin's folder; it shuts the device down before it answers.

use crate::emulator_boot::go;
use crate::screen_bridge::{self, Bridge, Controls, Screen};
use crate::simulator_set;
use crate::vm_store::{self, CONTROL};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use twin_core::bundle::RunRecord;
use twin_core::code::{Code, Failure};
use twin_core::screen_diff;
use twin_core::sim_input::{Action, Finger, Phase, key};
use twin_vz::{Simulator, Touch};

fn engine(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {e}"))
}

/// A flag one side sets and the other waits on.
#[derive(Default)]
struct Signal {
    set: Mutex<bool>,
    cv: Condvar,
}

impl Signal {
    fn lock(&self) -> MutexGuard<'_, bool> {
        self.set
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn raise(&self) {
        *self.lock() = true;
        self.cv.notify_all();
    }

    /// Waits until raised, and lowers it.
    fn take(&self) {
        let mut g = self.lock();
        while !*g {
            g = self
                .cv
                .wait(g)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        *g = false;
    }
}

/// How long the display may show the boot logo after SpringBoard says it started (it says so
/// about a second before the home screen is drawn); past it, the twin is ready as it is.
const DRAWN: Duration = Duration::from_secs(30);

/// The least time between two events of one finger: a frame. A client sends a drag's moves at
/// once; iOS reads a finger that crosses the screen in a few milliseconds as a press that carries
/// what it pressed, so the moves are paced as a finger moves.
const FINGER_STEP: Duration = Duration::from_millis(16);

/// One client's input to the device: its finger and when it last moved, and the device.
struct IosControls {
    finger: Finger,
    last: Instant,
    sim: Arc<Simulator>,
}

impl IosControls {
    fn apply(&mut self, actions: Vec<Action>) -> Result<(), Failure> {
        for a in actions {
            let done = match a {
                Action::Touch { x, y, phase } => {
                    if phase != Phase::Down {
                        crate::clock::sleep_until(self.last + FINGER_STEP);
                    }
                    self.last = crate::clock::now();
                    self.sim.touch(
                        x,
                        y,
                        match phase {
                            Phase::Down => Touch::Down,
                            Phase::Move => Touch::Move,
                            Phase::Up => Touch::Up,
                        },
                    )
                }
                Action::Key { usage, down } => self.sim.key(usage, down),
                Action::Button { code, down } => self.sim.button(code, down),
            };
            done.map_err(|e| engine("the simulator", e))?;
        }
        Ok(())
    }
}

impl Controls for IosControls {
    fn key(&mut self, down: bool, sym: u32) -> Result<(), Failure> {
        self.apply(key(down, sym))
    }

    fn pointer(&mut self, mask: u8, x: u16, y: u16, size: (u16, u16)) -> Result<(), Failure> {
        let actions = self.finger.event(mask, x, y, size);
        self.apply(actions)
    }
}

/// Reads the display each time it says it changed, into the screen.
fn read_frames(sim: &Arc<Simulator>, screen: &Arc<Screen>) {
    let changed = Arc::new(Signal::default());
    {
        let changed = Arc::clone(&changed);
        sim.on_change(move || changed.raise());
    }
    changed.raise();
    let (sim, screen) = (Arc::clone(sim), Arc::clone(screen));
    go("simulator-frames", move || {
        let mut buf = Vec::new();
        loop {
            changed.take();
            let Ok(f) = sim.frame(&mut buf) else { continue };
            let (w, h) = (f.width as usize, f.height as usize);
            screen.set(
                f.width,
                f.height,
                screen_diff::from_bgra(&buf, w, h, f.stride),
            );
        }
    });
}

/// Runs the twin whose device set is in `vm` until `down`; `on_run` hears the endpoints.
///
/// # Errors
/// `engine` when it runs already, Xcode or the device cannot be had, or `on_run`'s failure.
pub fn run(
    vm: &Path,
    on_run: impl FnOnce(&RunRecord) -> Result<(), Failure>,
) -> Result<(), Failure> {
    if vm_store::running(vm).is_some() {
        return Err(Failure::new(Code::Engine, "the twin runs already"));
    }
    let developer = simulator_set::developer()?;
    let udid = simulator_set::boot(&developer, vm)?;
    if let Ok(mut log) = std::fs::OpenOptions::new()
        .append(true)
        .open(vm.join(vm_store::LOG))
    {
        simulator_set::golden_once(&developer, vm, &udid, &mut log);
    }
    let served = serve(vm, &developer, &udid, on_run);
    if served.is_err() {
        let _ = simulator_set::shutdown(&developer, vm);
    }
    vm_store::clear_run(vm);
    served
}

fn serve(
    vm: &Path,
    developer: &Path,
    udid: &str,
    on_run: impl FnOnce(&RunRecord) -> Result<(), Failure>,
) -> Result<(), Failure> {
    let sim = Arc::new(
        Simulator::open(developer, &vm.join(simulator_set::SET), udid)
            .map_err(|e| engine("the simulator", e))?,
    );
    let screen = Arc::new(Screen::default());
    read_frames(&sim, &screen);
    screen.wait_drawn(DRAWN);
    screen.wait_still(Duration::from_secs(1), Duration::from_secs(8));
    let password = vm_store::random_password(8)?;
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| engine("no screen port", e))?;
    let port = listener
        .local_addr()
        .map_err(|e| engine("no screen port", e))?
        .port();
    let bridge = Arc::new(Bridge {
        screen,
        controls: Box::new(move || {
            Box::new(IosControls {
                finger: Finger::default(),
                last: crate::clock::now(),
                sim: Arc::clone(&sim),
            })
        }),
        password: password.clone(),
        name: "twin ios",
    });
    go("screen-server", move || {
        screen_bridge::serve(&listener, &bridge)
    });
    let rec = RunRecord {
        pid: i32::try_from(std::process::id()).map_err(|e| engine("pid", e))?,
        screen: format!("vnc://:{password}@127.0.0.1:{port}"),
        agent: String::new(),
        suspendable: false,
    };
    let stopped = Arc::new(Signal::default());
    let control = vm.join(CONTROL);
    let _ = std::fs::remove_file(&control);
    let listener = UnixListener::bind(&control).map_err(|e| engine("no control socket", e))?;
    {
        let (stopped, developer, vm) = (Arc::clone(&stopped), developer.to_owned(), vm.to_owned());
        go("control", move || {
            for conn in listener.incoming().flatten() {
                answer(conn, &developer, &vm, &stopped);
            }
        });
    }
    vm_store::write_run(vm, &rec)?;
    on_run(&rec)?;
    stopped.take();
    Ok(())
}

/// One control request: whatever it says, the device is shut down; answered once it is.
fn answer(conn: UnixStream, developer: &Path, vm: &Path, stopped: &Signal) {
    let mut line = String::new();
    let Ok(mut w) = conn.try_clone() else { return };
    if BufReader::new(conn).read_line(&mut line).is_err() {
        return;
    }
    let reply = match simulator_set::shutdown(developer, vm) {
        Ok(()) => "ok\n".to_owned(),
        Err(e) => format!("{}\n", e.message),
    };
    let _ = w.write_all(reply.as_bytes());
    stopped.raise();
}
