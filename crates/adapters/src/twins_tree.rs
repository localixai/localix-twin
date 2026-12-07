//! Whole directories in and out of a twin (docs/CONTRACT.md T18): a tar stream through the agent's
//! `sh` (T38), so modes, symbolic links and the files an app's signature covers arrive as they
//! are. Extended attributes stay behind: a quarantine flag carried into a guest would stop the app
//! there. The guest's path travels in a variable, so no shell text is built from it; the guest's
//! commands are its OS's (`shell::tree`: `tar.exe` under PowerShell on Windows, T64).

use crate::twins::Twins;
use crate::twins_agent::ShRequest;
use serde_json::json;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::JoinHandle;
use twin_core::code::{Code, Failure};
use twin_core::shell::{Stream, Tree, tree};

/// What a copy moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Copied {
    /// One file.
    File,
    /// A directory, whole.
    Dir,
}

/// The guest's side: its path, and no AppleDouble files from a macOS tar.
fn env(remote: &str) -> BTreeMap<String, String> {
    BTreeMap::from([
        ("COPYFILE_DISABLE".to_owned(), "1".to_owned()),
        ("TWIN_TREE".to_owned(), remote.to_owned()),
    ])
}

/// The host's tar, with `args`, its standard error read aside so it never blocks on a full pipe.
fn host_tar(args: &[&OsStr], io: (Stdio, Stdio)) -> Result<(Child, Errors), Failure> {
    let mut child = Command::new("tar")
        .args(args)
        .env("COPYFILE_DISABLE", "1")
        .stdin(io.0)
        .stdout(io.1)
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| Failure::new(Code::Engine, format!("cannot run tar on this machine: {e}")))?;
    let err = child.stderr.take();
    let reader = std::thread::Builder::new()
        .name("twin-tar-stderr".into())
        .spawn(move || {
            let mut v = Vec::new();
            if let Some(mut e) = err {
                let _ = e.read_to_end(&mut v);
            }
            v
        })
        .map_err(|e| Failure::new(Code::Engine, format!("cannot read tar's errors: {e}")))?;
    Ok((child, reader))
}

/// The host tar's standard error, as it is read.
type Errors = JoinHandle<Vec<u8>>;

/// Waits for the host's tar; a failure names what it said.
fn finish(mut child: Child, errors: Errors, what: &str) -> Result<(), Failure> {
    let status = child
        .wait()
        .map_err(|e| Failure::new(Code::Engine, format!("tar on this machine: {e}")))?;
    let said = errors.join().unwrap_or_default();
    if status.success() {
        return Ok(());
    }
    Err(Failure::new(
        Code::Engine,
        format!(
            "{what} on this machine failed ({status}): {}",
            String::from_utf8_lossy(&said).trim()
        ),
    ))
}

/// The guest's tar's exit: a failure names what it said.
fn guest_exit(code: i32, said: &[u8], what: &str) -> Result<(), Failure> {
    if code == 0 {
        return Ok(());
    }
    Err(Failure::new(
        Code::Guest,
        format!(
            "{what} in the twin exited {code}: {}",
            String::from_utf8_lossy(said).trim()
        ),
    ))
}

impl Twins {
    /// Copies the host directory `local` into the twin as `remote`, whole.
    ///
    /// # Errors
    /// `engine` when the host's tar fails, `guest` when the twin's does, then as `sh`.
    pub fn put_tree(&self, name: &str, local: &Path, remote: &str) -> Result<(), Failure> {
        let io = (Stdio::null(), Stdio::piped());
        let args = ["--no-xattrs", "-cf", "-", "-C"].map(OsStr::new);
        let args = [&args[..], &[local.as_os_str(), OsStr::new(".")]].concat();
        let (mut child, errors) = host_tar(&args, io)?;
        let packed = child
            .stdout
            .take()
            .ok_or_else(|| Failure::new(Code::Engine, "tar gave no output"))?;
        let req = ShRequest {
            command: self.tree_of(name)?.unpack,
            env: env(remote),
            ..ShRequest::default()
        };
        let mut said = Vec::new();
        let ran = self.sh(name, &req, Some(Box::new(packed)), &mut |s, b| {
            if s == Stream::Err {
                said.extend_from_slice(b);
            }
        });
        if ran.is_err() {
            let _ = child.kill();
        }
        let (code, _) = ran?;
        finish(child, errors, "packing")?;
        guest_exit(code, &said, "unpacking")
    }

    /// Copies the twin's directory `remote` to the host as `local`, whole.
    ///
    /// # Errors
    /// As `put_tree`, and `engine` when `local` cannot be made.
    pub fn get_tree(&self, name: &str, remote: &str, local: &Path) -> Result<(), Failure> {
        std::fs::create_dir_all(local).map_err(|e| {
            Failure::new(
                Code::Engine,
                format!("cannot make {}: {e}", local.display()),
            )
        })?;
        let io = (Stdio::piped(), Stdio::null());
        let args = ["-xpf", "-", "-C"].map(OsStr::new);
        let (mut child, errors) = host_tar(&[&args[..], &[local.as_os_str()]].concat(), io)?;
        let mut sink = child.stdin.take();
        let req = ShRequest {
            command: self.tree_of(name)?.pack,
            env: env(remote),
            ..ShRequest::default()
        };
        let mut said = Vec::new();
        let ran = self.sh(name, &req, None, &mut |s, b| match s {
            // A host tar that stopped reading has failed; `finish` says why.
            Stream::Out => {
                if sink.as_mut().is_some_and(|w| w.write_all(b).is_err()) {
                    sink = None;
                }
            }
            Stream::Err => said.extend_from_slice(b),
        });
        drop(sink);
        if ran.is_err() {
            let _ = child.kill();
        }
        let (code, _) = ran?;
        guest_exit(code, &said, "packing")?;
        finish(child, errors, "unpacking")
    }

    /// Whether `remote` is a directory in the twin.
    ///
    /// # Errors
    /// As `exec`.
    pub fn is_remote_dir(&self, name: &str, remote: &str) -> Result<bool, Failure> {
        let rec = self.record(name)?;
        let req = json!({ "op": "exec", "argv": tree(rec.os).is_dir, "env": env(remote) });
        let v = crate::agent_client::call(&self.agent(&rec)?, req)?;
        Ok(v.get("exit").and_then(serde_json::Value::as_i64) == Some(0))
    }

    /// The directory copy of twin `name`'s OS.
    fn tree_of(&self, name: &str) -> Result<Tree, Failure> {
        Ok(tree(self.record(name)?.os))
    }
}
