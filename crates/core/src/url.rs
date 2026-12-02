//! The endpoints a twin is reached by (docs/CONTRACT.md T5, T24): its screen,
//! `vnc://[:password@]host:port`, and its agent, `tcp://host:port`, `unix:<path>` or
//! `vsock:<port>`. Each keeps the text it was made from, so a record is written back as given.

use crate::code::Failure;

/// Where a twin's screen answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenUrl {
    text: String,
    password: Option<String>,
    host: String,
    port: u16,
}

impl ScreenUrl {
    /// Reads `vnc://[:password@]host:port`.
    ///
    /// # Errors
    /// `usage` for anything else.
    pub fn parse(text: &str) -> Result<Self, Failure> {
        let bad = || {
            Failure::usage(format!(
                "bad screen URL {text:?}: expected vnc://[:password@]host:port"
            ))
        };
        let rest = text.strip_prefix("vnc://").ok_or_else(bad)?;
        let (password, hostport) = match rest.rsplit_once('@') {
            Some((auth, hp)) => {
                let pw = auth.split_once(':').map_or(auth, |(_, p)| p);
                (Some(pw.to_owned()), hp)
            }
            None => (None, rest),
        };
        let (host, port) = host_port(hostport).ok_or_else(bad)?;
        Ok(Self {
            text: text.to_owned(),
            password,
            host,
            port,
        })
    }

    /// The text it was made from.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The password, when the URL carries one.
    #[must_use]
    pub fn password(&self) -> Option<&str> {
        self.password.as_deref()
    }

    /// The host.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The port.
    #[must_use]
    pub const fn port(&self) -> u16 {
        self.port
    }
}

/// Where a twin's agent answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentUrl {
    /// `tcp://host:port`.
    Tcp {
        /// The URL's text.
        text: String,
        /// The host.
        host: String,
        /// The port.
        port: u16,
    },
    /// `unix:<path>`.
    Unix {
        /// The socket's path.
        path: String,
    },
    /// `vsock:<port>`, inside a VM.
    Vsock {
        /// The port.
        port: u32,
    },
}

impl AgentUrl {
    /// Reads one of the three forms.
    ///
    /// # Errors
    /// `usage` for anything else.
    pub fn parse(text: &str) -> Result<Self, Failure> {
        let bad = || {
            Failure::usage(format!(
                "bad agent URL {text:?}: expected tcp://host:port, unix:<path> or vsock:<port>"
            ))
        };
        if let Some(rest) = text.strip_prefix("tcp://") {
            let (host, port) = host_port(rest).ok_or_else(bad)?;
            return Ok(Self::Tcp {
                text: text.to_owned(),
                host,
                port,
            });
        }
        if let Some(path) = text.strip_prefix("unix:") {
            if path.is_empty() {
                return Err(bad());
            }
            return Ok(Self::Unix {
                path: path.to_owned(),
            });
        }
        if let Some(port) = text.strip_prefix("vsock:") {
            return port
                .parse()
                .map(|port| Self::Vsock { port })
                .map_err(|e| Failure::usage(format!("{}: {e}", bad().message)));
        }
        Err(bad())
    }

    /// The URL as text.
    #[must_use]
    pub fn to_text(&self) -> String {
        match self {
            Self::Tcp { text, .. } => text.clone(),
            Self::Unix { path } => format!("unix:{path}"),
            Self::Vsock { port } => format!("vsock:{port}"),
        }
    }
}

/// `host:port`, the host non-empty (an IPv6 host in brackets).
fn host_port(text: &str) -> Option<(String, u16)> {
    let (host, port) = text.rsplit_once(':')?;
    let host = host.trim_start_matches('[').trim_end_matches(']');
    if host.is_empty() || host.contains('/') {
        return None;
    }
    Some((host.to_owned(), port.parse().ok()?))
}

#[cfg(test)]
#[path = "url_tests.rs"]
mod tests;
