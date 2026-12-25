//! Engines, the strategies that give twins their life (docs/CONTRACT.md T1, T12, T60): `attach`
//! for a machine somebody else runs, `vz` for a VM of this Mac (`vz_engine`), `emulator` for an
//! Android device of this Mac (`emulator_engine`). This is the one module
//! that names each engine; everything
//! else asks `for_kind`.

pub use crate::emulator_engine::Emulator;
pub use crate::simulator_engine::Simulator;
use crate::twins::Twins;
use crate::view_server;
pub use crate::vz_engine::Vz;
use crate::vz_runner::Options;
use std::net::{TcpStream, ToSocketAddrs};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;
use twin_core::bundle::{Bundle, RunRecord, Size};
use twin_core::code::{Code, Failure};
use twin_core::details::Machine;
use twin_core::record::{EngineKind, Record};

/// What a runner tells the one who started it, once the machine runs.
pub type OnRun = Box<dyn FnOnce(&RunRecord) -> Result<(), Failure> + Send>;

/// What a twin is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TwinState {
    /// Its screen answers.
    Running,
    /// Its screen does not answer.
    Stopped,
    /// Not looked at.
    Unknown,
}

impl TwinState {
    /// As the contract spells it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Stopped => "stopped",
            Self::Unknown => "unknown",
        }
    }
}

/// How a twin starts.
#[derive(Clone, Debug, Default)]
pub struct Up {
    /// Boot afresh, discarding a saved state.
    pub fresh: bool,
    /// Host folders shared with the guest, as `name=path[:ro]`.
    pub shares: Vec<String>,
}

/// How a twin stops.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Down {
    /// The guest shuts down; the plug is pulled if it does not in time.
    #[default]
    Stop,
    /// The machine's state is saved; the next `up` resumes it.
    Suspend,
    /// The plug is pulled.
    Kill,
}

/// One engine. `dir` is the twin's folder.
pub trait Engine {
    /// Its kind.
    fn kind(&self) -> EngineKind;
    /// The twin's state; `look` allows a quick probe of its screen.
    fn state(&self, rec: &Record, dir: &Path, look: bool) -> TwinState;
    /// What is known of the machine it runs on this Mac; none for a machine somebody else runs.
    fn machine(&self, _rec: &Record, _dir: &Path) -> Option<Machine> {
        None
    }
    /// Whether the twin's disk approves the agent's screen captures without the picker (T41,
    /// T43); none when this engine does not write the disk.
    fn capture_approved(&self, _rec: &Record, _dir: &Path) -> Option<bool> {
        None
    }
    /// Starts the twin.
    ///
    /// # Errors
    /// `unsupported` when the engine does not start twins, `engine` when starting fails.
    fn up(&self, rec: &Record, dir: &Path, how: &Up) -> Result<(), Failure>;
    /// Stops the twin.
    ///
    /// # Errors
    /// `unsupported` when the engine does not stop twins, `engine` when stopping fails.
    fn down(&self, rec: &Record, dir: &Path, how: Down) -> Result<(), Failure>;

    /// Why `down` would refuse `how`, told before anything is done for it.
    ///
    /// # Errors
    /// `unsupported` for a way of stopping this twin does not have.
    fn may_down(&self, _: &Record, _: &Path, _: Down) -> Result<(), Failure> {
        Ok(())
    }
    /// Where the machine's bundle of the twin in `dir` is.
    fn bundle(&self, dir: &Path) -> PathBuf {
        dir.join("vm")
    }
    /// Clones the bundle at `from` into `to` at `size`.
    ///
    /// # Errors
    /// `unsupported` for an engine that runs no machine here, else the clone's failure.
    fn clone_bundle(&self, _from: &Path, _to: &Path, _size: Size) -> Result<Bundle, Failure> {
        Err(Failure::new(
            Code::Unsupported,
            "this engine keeps no machine on this Mac",
        ))
    }
    /// The agent's address of the twin in `dir` before its first run, where it is known then.
    fn agent_before_run(&self, _dir: &Path) -> Option<String> {
        None
    }
    /// Runs the twin's machine in this process until it stops (`twin run`): the runner.
    ///
    /// # Errors
    /// `unsupported` for an engine that runs no machine here, else the runner's failure.
    fn run(
        &self,
        home: PathBuf,
        rec: &Record,
        opts: Options,
        on_run: OnRun,
    ) -> Result<(), Failure> {
        let _ = (home, opts, on_run);
        Err(Failure::new(
            Code::Unsupported,
            format!("{} is not run by this twin", rec.name),
        ))
    }
    /// The live screen of the twin in `dir`, which runs (T68).
    ///
    /// # Errors
    /// `engine` when its runner serves none.
    fn view(&self, rec: &Record, dir: &Path) -> Result<UnixStream, Failure> {
        view_server::connect(&self.bundle(dir), rec.name.as_str())
    }
    /// Waits until the twin's agent can run a command (T57).
    ///
    /// # Errors
    /// `timeout`, or the agent's failure.
    fn wait_ready(&self, twins: &Twins, rec: &Record, within: Duration) -> Result<(), Failure> {
        let _ = within;
        twins.exec(
            rec.name.as_str(),
            &["/usr/bin/true".to_owned()],
            None,
            Some(ASK_MS),
        )?;
        Ok(())
    }
}

/// How long one command may take on a twin somebody else runs, asked whether it is up.
const ASK_MS: u64 = 5_000;

/// A machine somebody else runs.
pub struct Attach;

const PROBE: Duration = Duration::from_millis(300);

impl Engine for Attach {
    fn kind(&self) -> EngineKind {
        EngineKind::Attach
    }

    fn state(&self, rec: &Record, _: &Path, look: bool) -> TwinState {
        if !look {
            return TwinState::Unknown;
        }
        let addr = (rec.screen.host(), rec.screen.port())
            .to_socket_addrs()
            .ok()
            .and_then(|mut a| a.next());
        match addr.map(|a| TcpStream::connect_timeout(&a, PROBE)) {
            Some(Ok(_)) => TwinState::Running,
            Some(Err(_)) | None => TwinState::Stopped,
        }
    }

    fn up(&self, rec: &Record, _: &Path, _: &Up) -> Result<(), Failure> {
        Err(Failure::new(
            Code::Unsupported,
            format!("{} is attached: whoever runs it starts it", rec.name),
        ))
    }

    fn view(&self, rec: &Record, _: &Path) -> Result<UnixStream, Failure> {
        Err(Failure::new(
            Code::Unsupported,
            format!(
                "{} is attached: twin shows live the machines it runs itself; `twin show` gives \
                 the screen's address for a VNC viewer",
                rec.name
            ),
        ))
    }

    fn down(&self, rec: &Record, dir: &Path, how: Down) -> Result<(), Failure> {
        self.may_down(rec, dir, how)
    }

    fn may_down(&self, rec: &Record, _: &Path, _: Down) -> Result<(), Failure> {
        Err(Failure::new(
            Code::Unsupported,
            format!("{} is attached: whoever runs it stops it", rec.name),
        ))
    }
}

/// The engine of a kind.
#[must_use]
pub fn for_kind(kind: EngineKind) -> &'static dyn Engine {
    match kind {
        EngineKind::Attach => &Attach,
        EngineKind::Vz => &Vz,
        EngineKind::Emulator => &Emulator,
        EngineKind::Simulator => &Simulator,
    }
}

/// Frees the folder of a twin whose record cannot be read, so its engine is not known: what a dead
/// runner left of a phone is ended, as each engine's `down` does.
///
/// # Errors
/// `engine` while a runner holds the machine, or when what is left does not end.
pub fn free_unrecorded(dir: &Path) -> Result<(), Failure> {
    let vm = dir.join("vm");
    if crate::vm_store::held(&vm) {
        let runner = crate::vm_store::running(&vm)
            .map(|r| r.pid)
            .or_else(|| crate::run_lock::pid(&vm))
            .map_or_else(String::new, |pid| format!(" (process {pid})"));
        return Err(Failure::new(
            Code::Engine,
            format!("its machine still runs: end its runner{runner} first"),
        ));
    }
    crate::emulator_left::end(&vm, nix::sys::signal::Signal::SIGKILL)?;
    crate::simulator_set::shutdown_all(&vm);
    Ok(())
}

/// Where a twin may come from: an image of this store, another twin of this Mac, or a Tart VM
/// folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A bundle: an image's or a twin's `vm/`.
    Bundle(PathBuf),
    /// A Tart VM folder.
    Tart(PathBuf),
}

/// Finds what `from` names: an image, then a twin, then a folder on disk.
///
/// # Errors
/// `not_found` when nothing is called that, `engine` for a folder that is no VM image.
pub fn source(from: &str, images: &Path, twins: &Path) -> Result<Source, Failure> {
    for dir in [
        images.join(from),
        twins.join(from).join("vm"),
        twins.join(from),
    ] {
        if valid_leaf(from) && dir.join(crate::vm_store::VM_JSON).is_file() {
            return Ok(Source::Bundle(dir));
        }
    }
    let path = Path::new(from);
    if path.join(crate::vm_store::VM_JSON).is_file() {
        return Ok(Source::Bundle(path.to_path_buf()));
    }
    if path.is_dir() {
        let missing: Vec<&str> = ["config.json", "disk.img", "nvram.bin"]
            .into_iter()
            .filter(|f| !path.join(f).is_file())
            .collect();
        if missing.is_empty() {
            return Ok(Source::Tart(path.to_path_buf()));
        }
        return Err(Failure::new(
            Code::Engine,
            format!(
                "{} is not a VM image: no {}",
                path.display(),
                missing.join(", ")
            ),
        ));
    }
    Err(Failure::new(
        Code::NotFound,
        format!("no image, twin or VM folder {from}"),
    ))
}

fn valid_leaf(name: &str) -> bool {
    !name.is_empty() && !name.contains('/') && !name.starts_with('.')
}
