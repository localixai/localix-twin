//! A connection to a twin's agent (docs/CONTRACT.md T25) that is given up at one moment, however
//! the agent spends the time until then: a socket's own timeout starts again at every byte.

use crate::agent_client::unreachable;
use crate::clock;
use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};
use twin_core::code::{Code, Failure};
use twin_core::url::AgentUrl;

const CONNECT: Duration = Duration::from_secs(4);

/// One handle of the socket.
pub(crate) enum Link {
    Tcp(TcpStream),
    Unix(UnixStream),
}

impl Link {
    fn again(&self) -> std::io::Result<Self> {
        Ok(match self {
            Self::Tcp(s) => Self::Tcp(s.try_clone()?),
            Self::Unix(s) => Self::Unix(s.try_clone()?),
        })
    }

    fn read_within(&self, left: Duration) {
        // Refused for a peer that is gone, whose read ends by itself, or a time too long to matter.
        let _ = match self {
            Self::Tcp(s) => s.set_read_timeout(Some(left)),
            Self::Unix(s) => s.set_read_timeout(Some(left)),
        };
    }

    fn hang_up(&self) {
        // Refused only when the connection is over already.
        let _ = match self {
            Self::Tcp(s) => s.shutdown(Shutdown::Both),
            Self::Unix(s) => s.shutdown(Shutdown::Both),
        };
    }
}

impl Read for Link {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Self::Tcp(s) => s.read(buf),
            Self::Unix(s) => s.read(buf),
        }
    }
}

impl Write for Link {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            Self::Tcp(s) => s.write(buf),
            Self::Unix(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The half that reads, and the moment the agent has until. Past it every read is `TimedOut`.
pub(crate) struct Reader {
    link: Link,
    until: Option<Instant>,
}

/// The connection's halves: what is read, and what is written.
pub(crate) type Halves = (Reader, Link);

impl Reader {
    /// Runs `f`, whose time is not the agent's: the caller's own work with what was read.
    pub(crate) fn aside<T>(&mut self, f: impl FnOnce() -> T) -> T {
        let began = clock::now();
        let out = f();
        self.until = self
            .until
            .and_then(|u| u.checked_add(clock::now().saturating_duration_since(began)));
        out
    }

    /// Writes `text` to the connection's other half, `w`.
    ///
    /// # Errors
    /// The socket's own, or `TimedOut` for an agent that did not take it in time.
    pub(crate) fn send(&self, w: &mut Link, text: &str) -> std::io::Result<()> {
        let Some(until) = self.until else {
            return w.write_all(text.as_bytes());
        };
        // A write timeout would start again whenever the agent reads a little, inside one write.
        let (sent, over) = channel::<()>();
        std::thread::scope(|s| {
            std::thread::Builder::new()
                .name("twin-agent-send".into())
                .spawn_scoped(s, move || {
                    if over.recv_timeout(clock::left(until)) == Err(RecvTimeoutError::Timeout) {
                        self.link.hang_up();
                    }
                })?;
            let wrote = w.write_all(text.as_bytes());
            drop(sent);
            wrote
        })
        .map_err(|e| {
            if clock::left(until).is_zero() {
                ErrorKind::TimedOut.into()
            } else {
                e
            }
        })
    }
}

impl Read for Reader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if let Some(until) = self.until {
            let left = clock::left(until);
            if left.is_zero() {
                return Err(ErrorKind::TimedOut.into());
            }
            self.link.read_within(left);
        }
        self.link.read(buf)
    }
}

/// Connects to the agent, which has `held` from then on; with none, as long as it takes.
///
/// # Errors
/// `unreachable`, or `unsupported` for an address only a twin's engine reaches.
pub(crate) fn connect(url: &AgentUrl, held: Option<Duration>) -> Result<Halves, Failure> {
    let e = |e: std::io::Error| unreachable(url, &e.to_string());
    let link = match url {
        AgentUrl::Tcp { host, port, .. } => {
            let addr = (host.as_str(), *port)
                .to_socket_addrs()
                .map_err(e)?
                .next()
                .ok_or_else(|| unreachable(url, "no address"))?;
            Link::Tcp(TcpStream::connect_timeout(&addr, CONNECT).map_err(e)?)
        }
        AgentUrl::Unix { path } => Link::Unix(UnixStream::connect(path).map_err(e)?),
        AgentUrl::Vsock { .. } => {
            return Err(Failure::new(
                Code::Unsupported,
                "a vsock agent is reached through its twin's engine",
            ));
        }
    };
    let reader = Reader {
        link: link.again().map_err(e)?,
        until: held.and_then(|h| clock::now().checked_add(h)),
    };
    Ok((reader, link))
}
