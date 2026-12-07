//! Engines, the strategies that give twins their life (docs/CONTRACT.md T1, T12): `attach` for a
//! machine somebody else runs, `vz` for a VM of this Mac (`vz_engine`). This is the one module
//! that names each engine; everything else asks `for_kind`.

pub use crate::vz_engine::Vz;
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_core::details::Machine;
use twin_core::record::{EngineKind, Record};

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
}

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

    fn down(&self, rec: &Record, _: &Path, _: Down) -> Result<(), Failure> {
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
    }
}

/// Where a `vz` twin may come from: an image of this store, another `vz` twin, or a Tart VM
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
    for dir in [images.join(from), twins.join(from).join("vm")] {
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
