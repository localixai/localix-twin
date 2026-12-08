//! A twin's record, `twin.json` (docs/CONTRACT.md T3): version 1, its name, its engine, its guest
//! OS and its endpoints. Read strictly: a field this version does not know is an error.

use crate::code::{Code, Failure};
use crate::name::TwinName;
use crate::url::{AgentUrl, ScreenUrl};
use serde::{Deserialize, Serialize};

/// The record's format version.
pub const RECORD_VERSION: u32 = 1;

/// The strategy that gives a twin its life (T1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineKind {
    /// A machine somebody else runs, reached by its endpoints.
    Attach,
    /// Apple's Virtualization framework on this Mac.
    Vz,
    /// The Android emulator on this Mac, its screen served by twin (T60).
    Emulator,
    /// Xcode's iOS Simulator on this Mac, its screen served by twin (T61).
    Simulator,
}

impl EngineKind {
    /// The engine as the record spells it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Attach => "attach",
            Self::Vz => "vz",
            Self::Emulator => "emulator",
            Self::Simulator => "simulator",
        }
    }

    fn parse(text: &str) -> Result<Self, Failure> {
        match text {
            "attach" => Ok(Self::Attach),
            "vz" => Ok(Self::Vz),
            "emulator" => Ok(Self::Emulator),
            "simulator" => Ok(Self::Simulator),
            other => Err(Failure::usage(format!(
                "unknown engine {other:?}: attach, vz, emulator or simulator"
            ))),
        }
    }
}

/// The guest's operating system: it picks the OS strategy (styling, paths).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    /// macOS.
    Macos,
    /// Linux.
    Linux,
    /// Android.
    Android,
    /// iOS.
    Ios,
}

impl Os {
    /// Reads `macos`, `linux`, `android` or `ios`.
    ///
    /// # Errors
    /// `usage` for anything else.
    pub fn parse(text: &str) -> Result<Self, Failure> {
        match text {
            "macos" => Ok(Self::Macos),
            "linux" => Ok(Self::Linux),
            "android" => Ok(Self::Android),
            "ios" => Ok(Self::Ios),
            other => Err(Failure::usage(format!(
                "unknown OS {other:?}: macos, linux, android or ios"
            ))),
        }
    }

    /// The OS as the contract spells it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Macos => "macos",
            Self::Linux => "linux",
            Self::Android => "android",
            Self::Ios => "ios",
        }
    }
}

/// A valid record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// The twin's name.
    pub name: TwinName,
    /// Its engine.
    pub engine: EngineKind,
    /// Its guest OS.
    pub os: Os,
    /// Its screen.
    pub screen: ScreenUrl,
    /// Its agent, when it has one.
    pub agent: Option<AgentUrl>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    version: u32,
    name: String,
    engine: String,
    os: String,
    screen: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    agent: Option<String>,
}

impl Record {
    /// Reads a record's JSON text; `dir_name` is the directory it was found in.
    ///
    /// # Errors
    /// `engine` naming what is wrong: bad JSON, an unknown field or version, a name that is not
    /// its directory's, a bad endpoint.
    pub fn from_json(text: &str, dir_name: &str) -> Result<Self, Failure> {
        let bad =
            |why: String| Failure::new(Code::Engine, format!("twin.json of {dir_name}: {why}"));
        let wire: Wire = serde_json::from_str(text).map_err(|e| bad(e.to_string()))?;
        if wire.version != RECORD_VERSION {
            return Err(bad(format!(
                "version {} is not {RECORD_VERSION}",
                wire.version
            )));
        }
        if wire.name != dir_name {
            return Err(bad(format!("name {:?} is not its directory's", wire.name)));
        }
        Ok(Self {
            name: TwinName::parse(&wire.name).map_err(|e| bad(e.message))?,
            engine: EngineKind::parse(&wire.engine).map_err(|e| bad(e.message))?,
            os: Os::parse(&wire.os).map_err(|e| bad(e.message))?,
            screen: ScreenUrl::parse(&wire.screen).map_err(|e| bad(e.message))?,
            agent: wire
                .agent
                .as_deref()
                .map(AgentUrl::parse)
                .transpose()
                .map_err(|e| bad(e.message))?,
        })
    }

    fn wire(&self) -> Wire {
        Wire {
            version: RECORD_VERSION,
            name: self.name.as_str().to_owned(),
            engine: self.engine.as_str().to_owned(),
            os: self.os.as_str().to_owned(),
            screen: self.screen.as_str().to_owned(),
            agent: self.agent.as_ref().map(AgentUrl::to_text),
        }
    }

    /// The record as a JSON value.
    #[must_use]
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::to_value(self.wire()).unwrap_or_default()
    }

    /// The record as the text of `twin.json`, in the documented field order.
    #[must_use]
    pub fn to_text(&self) -> String {
        serde_json::to_string_pretty(&self.wire()).unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "record_tests.rs"]
mod tests;
