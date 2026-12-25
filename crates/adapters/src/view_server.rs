//! The live screen of a running twin (docs/CONTRACT.md T68): its runner serves viewers on a socket
//! in the twin's folder, for this user alone, each on a thread of its own, and `twin view` carries
//! one's bytes between that socket and its standard input and output.

use crate::emulator_boot::go;
use crate::view_device::Device;
use crate::viewer::Viewer;
use std::io::{Read, Write};
use std::net::Shutdown;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;
use twin_core::code::{Code, Failure};

/// How long the viewers may take to hear that the twin ends.
const TOLD: Duration = Duration::from_secs(1);

/// The socket's file in `vm/`.
pub const VIEW: &str = "view.sock";

fn engine(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {e}"))
}

/// The viewers of one running twin.
#[derive(Default)]
pub struct Viewers {
    here: Mutex<Vec<Weak<Viewer>>>,
}

impl Viewers {
    /// Serves `device` of the twin whose machine is in `vm`, for as long as the process lives.
    ///
    /// # Errors
    /// `engine` when the socket cannot be made.
    pub fn serve(vm: &Path, device: Arc<dyn Device>) -> Result<Arc<Self>, Failure> {
        let path = vm.join(VIEW);
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).map_err(|e| engine("no socket for viewers", e))?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| engine("no socket for viewers", e))?;
        // `<home>/twins/<name>/vm`.
        let name = vm
            .parent()
            .and_then(Path::file_name)
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let all = Arc::new(Self::default());
        let mine = Arc::clone(&all);
        go("view-server", move || {
            for stream in listener.incoming().flatten() {
                let (all, name, device) = (Arc::clone(&mine), name.clone(), Arc::clone(&device));
                go("view-shows", move || {
                    if let Err(e) = all.attend(stream, &name, device) {
                        let _ = writeln!(std::io::stderr(), "view: {}", e.message);
                    }
                });
            }
        });
        Ok(all)
    }

    fn attend(
        &self,
        stream: UnixStream,
        name: &str,
        device: Arc<dyn Device>,
    ) -> Result<(), Failure> {
        let viewer = Arc::new(Viewer::new(&stream, name, device)?);
        let mut here = self.here.lock().unwrap_or_else(PoisonError::into_inner);
        here.retain(|v| v.strong_count() > 0);
        here.push(Arc::downgrade(&viewer));
        drop(here);
        viewer.serve(stream)
    }

    /// The twin ends: every viewer is told why, and let go.
    pub fn end(&self, why: &str) {
        let here = std::mem::take(&mut *self.here.lock().unwrap_or_else(PoisonError::into_inner));
        let (tx, told) = channel::<()>();
        for viewer in here.iter().filter_map(Weak::upgrade) {
            let (why, tx) = (why.to_owned(), tx.clone());
            go("view-ends", move || {
                viewer.end(&why);
                // What it held of the device, a file it shares among it, goes before the process.
                viewer.wait_left(TOLD);
                drop(tx);
            });
        }
        drop(tx);
        // One that takes nothing any more does not hold the twin's end up.
        let _ = told.recv_timeout(TOLD);
    }
}

/// The stream of a new viewer of the running twin whose machine is in `vm`.
///
/// # Errors
/// `engine` when nobody serves it there.
pub fn connect(vm: &Path, name: &str) -> Result<UnixStream, Failure> {
    UnixStream::connect(vm.join(VIEW)).map_err(|e| {
        Failure::new(
            Code::Engine,
            format!(
                "{name} runs without a live screen ({e}): it was started by an older twin; \
                 `twin down {name}`, then `twin up {name}`"
            ),
        )
    })
}

/// Carries `stream` until the twin ends it or `input` ends: what comes to `output` at once, what
/// `input` says to the twin.
///
/// # Errors
/// `engine` when the stream breaks; whoever reads `output` leaving is no failure.
pub fn carry(
    mut stream: UnixStream,
    mut input: impl Read + Send + 'static,
    mut output: impl Write,
) -> Result<(), Failure> {
    let mut to = stream
        .try_clone()
        .map_err(|e| engine("the twin's live screen", e))?;
    go("view-input", move || {
        let mut buf = vec![0u8; 16 << 10];
        while let Ok(n @ 1..) = input.read(&mut buf) {
            if to.write_all(buf.get(..n).unwrap_or_default()).is_err() {
                break;
            }
        }
        // The end of the input is the end of the view.
        let _ = to.shutdown(Shutdown::Both);
    });
    let mut buf = vec![0u8; 256 << 10];
    loop {
        match stream.read(&mut buf) {
            Ok(0) => return Ok(()),
            Ok(n) => {
                let said = output.write_all(buf.get(..n).unwrap_or_default());
                if said.and_then(|()| output.flush()).is_err() {
                    return Ok(());
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(engine("the twin's live screen", e)),
        }
    }
}
