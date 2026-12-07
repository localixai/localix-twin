//! Who the agent answers (docs/CONTRACT.md T24, T64). Started with `--token-file`, the agent
//! answers a connection only after its first line, the host's hello, carries the token; with no
//! token known yet it answers nobody. It learns the token from the answer to its announcement
//! (`--announce`) and keeps it in that file, so a clone's agent knows it from the start. Without
//! a token file every connection is answered, as on a unix socket or vsock.

use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;
use twin_core::agent_token::Token;
use twin_core::code::{Code, Failure};

/// How long the announcement waits to connect, and then for the host's answer.
const ANNOUNCE: Duration = Duration::from_secs(10);

/// What a connection's first line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admit {
    /// No token is asked for: the line is the first request.
    Request,
    /// The token's hello: the connection is answered from its next line.
    Hello,
    /// Anything else: the connection is closed unanswered.
    Refused,
}

/// The agent's gate.
#[derive(Debug)]
pub struct Gate {
    file: Option<PathBuf>,
    token: RwLock<Option<Token>>,
}

impl Gate {
    /// A gate that asks for nothing.
    #[must_use]
    pub fn open() -> Arc<Self> {
        Arc::new(Self {
            file: None,
            token: RwLock::new(None),
        })
    }

    /// A gate keeping its token in `file`, read when it is there.
    ///
    /// # Errors
    /// `usage` when the file holds something else than a token, `guest` when it cannot be read.
    pub fn from_file(file: &Path) -> Result<Arc<Self>, Failure> {
        let token =
            match std::fs::read_to_string(file) {
                Ok(text) => Some(Token::parse(&text).map_err(|f| {
                    Failure::new(f.code, format!("{}: {}", file.display(), f.message))
                })?),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => {
                    return Err(Failure::new(
                        Code::Guest,
                        format!("cannot read {}: {e}", file.display()),
                    ));
                }
            };
        Ok(Arc::new(Self {
            file: Some(file.to_owned()),
            token: RwLock::new(token),
        }))
    }

    /// What `line`, a connection's first, is.
    #[must_use]
    pub fn admit(&self, line: &str) -> Admit {
        if self.file.is_none() {
            return Admit::Request;
        }
        let known = self.token.read().unwrap_or_else(PoisonError::into_inner);
        match known.as_ref() {
            Some(t) if t.heard_in(line) => Admit::Hello,
            Some(_) | None => Admit::Refused,
        }
    }

    /// Keeps `token` when none is known yet, in memory and in the file; a known one stays.
    pub fn learn(&self, token: &Token) {
        let Some(file) = &self.file else { return };
        let mut known = self.token.write().unwrap_or_else(PoisonError::into_inner);
        if known.is_some() {
            return;
        }
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(file, token.as_str());
        *known = Some(token.clone());
    }
}

/// Says once, on a thread of its own, that the agent is up: connects to `to`, writes the line
/// `ready`, and learns the token the host answers with. A host that is not there changes nothing.
pub fn announce(to: &str, gate: Arc<Gate>) {
    let to = to.to_owned();
    let _ = std::thread::Builder::new()
        .name("twin-announce".into())
        .spawn(move || {
            if let Some(token) = announce_once(&to) {
                gate.learn(&token);
            }
        });
}

fn announce_once(to: &str) -> Option<Token> {
    let addr: SocketAddr = to.to_socket_addrs().ok()?.next()?;
    let mut s = TcpStream::connect_timeout(&addr, ANNOUNCE).ok()?;
    s.write_all(b"ready\n").ok()?;
    s.set_read_timeout(Some(ANNOUNCE)).ok()?;
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).ok()?;
    Token::from_hello(&line)
}

#[cfg(test)]
#[path = "agent_gate_tests.rs"]
mod tests;
