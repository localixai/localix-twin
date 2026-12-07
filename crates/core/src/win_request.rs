//! What a Windows image is asked for (docs/CONTRACT.md T58): its language, edition and product key,
//! each a type made only by its parser (LS-TYPE-2), so nothing a person typed reaches the answer
//! file or a program unchecked; and the machine a new image gets unless told.

use crate::code::Failure;

/// CPUs of a new Windows image.
pub const DEFAULT_CPUS: u32 = 4;
/// Memory of a new Windows image, in MiB: a Rust build in the guest runs out of 4096.
pub const DEFAULT_MEMORY_MIB: u64 = 6144;
/// The disk of a new Windows image, in GiB, sparse.
pub const DEFAULT_DISK_GIB: u64 = 64;
/// The display of a new Windows image, in pixels.
pub const DEFAULT_DISPLAY: (u32, u32) = (2560, 1600);
/// The scale every Windows image is made at, in percent: sharp pictures on a 2560x1600 screen.
pub const SCALE_PERCENT: u32 = 200;

/// A language tag, lower case: `en-us`, `sr-latn-rs`, `es-419`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Lang(String);

impl Lang {
    /// Reads a tag: a language of two or three letters, then at most two subtags, each a script
    /// (four letters) or a region (two letters or three digits), joined by `-`.
    ///
    /// # Errors
    /// `usage` for anything else.
    pub fn parse(text: &str) -> Result<Self, Failure> {
        let lower = text.to_ascii_lowercase();
        let parts: Vec<&str> = lower.split('-').collect();
        let well_formed = match parts.split_first() {
            Some((first, rest)) => {
                (2..=3).contains(&first.len())
                    && first.bytes().all(|b| b.is_ascii_lowercase())
                    && rest.len() <= 2
                    && rest.iter().all(|p| subtag(p))
            }
            None => false,
        };
        if well_formed {
            Ok(Self(lower))
        } else {
            Err(Failure::usage(format!(
                "--lang {text:?} is not a language tag such as en-us, de-de or sr-latn-rs"
            )))
        }
    }

    /// English as the United States writes it, the language of the pinned ISO.
    #[must_use]
    pub fn en_us() -> Self {
        Self("en-us".into())
    }

    /// The tag as the catalog writes it, lower case.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The tag as Windows writes it: `en-US`, `sr-Latn-RS`.
    #[must_use]
    pub fn windows_tag(&self) -> String {
        let parts: Vec<String> = self
            .0
            .split('-')
            .enumerate()
            .map(|(i, p)| match (i, p.len()) {
                (0, _) => p.to_owned(),
                (_, 4) => {
                    let mut c = p.chars();
                    c.next()
                        .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
                        .unwrap_or_default()
                }
                _ => p.to_ascii_uppercase(),
            })
            .collect();
        parts.join("-")
    }
}

/// A subtag after the language: a script or a region.
fn subtag(p: &str) -> bool {
    match p.len() {
        2 | 4 => p.bytes().all(|b| b.is_ascii_lowercase()),
        3 => p.bytes().all(|b| b.is_ascii_digit()),
        _ => false,
    }
}

/// The consumer editions the catalog's file holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edition {
    /// Windows 11 Pro.
    Pro,
    /// Windows 11 Home.
    Home,
    /// Windows 11 Education.
    Education,
}

impl Edition {
    /// Reads `pro`, `home` or `education`.
    ///
    /// # Errors
    /// `usage` for another word.
    pub fn parse(text: &str) -> Result<Self, Failure> {
        match text {
            "pro" => Ok(Self::Pro),
            "home" => Ok(Self::Home),
            "education" => Ok(Self::Education),
            other => Err(Failure::usage(format!(
                "--edition {other:?}: pro, home or education"
            ))),
        }
    }

    /// The edition's word on the command line.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pro => "pro",
            Self::Home => "home",
            Self::Education => "education",
        }
    }

    /// Its image's `EDITIONID` inside the ESD.
    #[must_use]
    pub const fn edition_id(self) -> &'static str {
        match self {
            Self::Pro => "Professional",
            Self::Home => "Core",
            Self::Education => "Education",
        }
    }

    /// Microsoft's generic installation key for it: installs, never activates.
    #[must_use]
    pub fn generic_key(self) -> ProductKey {
        ProductKey(
            match self {
                Self::Pro => "VK7JG-NPHTM-C97JM-9MPGT-3V66T",
                Self::Home => "YTMG3-N6DKC-DKB77-7M9GH-8HVX7",
                Self::Education => "YNMGQ-8RYV3-4PGQ3-C8XTP-7CFBY",
            }
            .into(),
        )
    }
}

/// A product key: five groups of five letters or digits, upper case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProductKey(String);

impl ProductKey {
    /// Reads a key in any case.
    ///
    /// # Errors
    /// `usage` for anything else.
    pub fn parse(text: &str) -> Result<Self, Failure> {
        let upper = text.to_ascii_uppercase();
        let groups: Vec<&str> = upper.split('-').collect();
        if groups.len() == 5
            && groups
                .iter()
                .all(|g| g.len() == 5 && g.bytes().all(|b| b.is_ascii_alphanumeric()))
        {
            Ok(Self(upper))
        } else {
            Err(Failure::usage(
                "--key is five groups of five letters or digits joined by -",
            ))
        }
    }

    /// The key as Windows reads it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
#[path = "win_request_tests.rs"]
mod tests;
