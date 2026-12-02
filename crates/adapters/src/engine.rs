//! Engines, the strategies that give twins their life (docs/CONTRACT.md T1, T12): `attach` for a
//! machine somebody else runs, `vz` for a VM of this Mac. This is the one module that names
//! each engine; everything else asks `for_kind`.

use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::Duration;
use twin_core::code::{Code, Failure};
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

/// One engine.
pub trait Engine {
    /// Its kind.
    fn kind(&self) -> EngineKind;
    /// The twin's state; `look` allows a quick probe of its screen.
    fn state(&self, rec: &Record, look: bool) -> TwinState;
    /// Starts the twin.
    ///
    /// # Errors
    /// `unsupported` when the engine does not start twins, `engine` when starting fails.
    fn up(&self, rec: &Record) -> Result<(), Failure>;
    /// Stops the twin.
    ///
    /// # Errors
    /// `unsupported` when the engine does not stop twins, `engine` when stopping fails.
    fn down(&self, rec: &Record) -> Result<(), Failure>;
}

/// A machine somebody else runs.
pub struct Attach;

/// Apple's Virtualization framework. This build has no VM runner yet: it says so.
pub struct Vz;

const PROBE: Duration = Duration::from_millis(300);

impl Engine for Attach {
    fn kind(&self) -> EngineKind {
        EngineKind::Attach
    }

    fn state(&self, rec: &Record, look: bool) -> TwinState {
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

    fn up(&self, rec: &Record) -> Result<(), Failure> {
        Err(Failure::new(
            Code::Unsupported,
            format!("{} is attached: whoever runs it starts it", rec.name),
        ))
    }

    fn down(&self, rec: &Record) -> Result<(), Failure> {
        Err(Failure::new(
            Code::Unsupported,
            format!("{} is attached: whoever runs it stops it", rec.name),
        ))
    }
}

fn no_vz() -> Failure {
    Failure::new(
        Code::Unsupported,
        "this build of twin has no vz engine yet; attach a running machine with `twin attach`",
    )
}

impl Engine for Vz {
    fn kind(&self) -> EngineKind {
        EngineKind::Vz
    }

    fn state(&self, _: &Record, _: bool) -> TwinState {
        TwinState::Unknown
    }

    fn up(&self, _: &Record) -> Result<(), Failure> {
        Err(no_vz())
    }

    fn down(&self, _: &Record) -> Result<(), Failure> {
        Err(no_vz())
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

/// Checks that `from` is a VM image a `vz` twin could be cloned from (a bundle of
/// `config.json`, `disk.img` and `nvram.bin`).
///
/// # Errors
/// `engine` for a folder that is no image, `unsupported` while this build has no vz engine.
pub fn check_image(from: &Path) -> Result<(), Failure> {
    let missing: Vec<&str> = ["config.json", "disk.img", "nvram.bin"]
        .into_iter()
        .filter(|f| !from.join(f).is_file())
        .collect();
    if !missing.is_empty() {
        return Err(Failure::new(
            Code::Engine,
            format!(
                "{} is not a VM image: no {}",
                from.display(),
                missing.join(", ")
            ),
        ));
    }
    Err(no_vz())
}
