//! Where a Windows image comes from (docs/CONTRACT.md T58): Microsoft's Media Creation Tool
//! catalog read into the one file it is made from (the Arm64 ESD of the consumer editions in the
//! language asked for, with its size and SHA-1), the catalog's address held to https or this
//! Mac's loopback, and the pinned ISO an English install falls back to. Fetching, unpacking and
//! checking the digests are the adapters'.

use crate::code::{Code, Failure};
use crate::win_request::Lang;
use std::collections::BTreeSet;

/// Microsoft's Media Creation Tool catalog for Windows 11.
pub const MICROSOFT_CATALOG: &str = "https://go.microsoft.com/fwlink/?LinkId=2156292";

/// What a catalog's `<Edition>` says for the file holding the consumer editions (Home, Pro,
/// Education and their N variants); the edition installed is picked inside it (`win_media`).
const CONSUMER: &str = "professional";

/// A digest a download is checked against, lower-case hex.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Digest {
    /// SHA-1, as the catalog gives it.
    Sha1(String),
    /// SHA-256, as `twin` pins it.
    Sha256(String),
}

/// The ESD the catalog names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Esd {
    /// Where it is downloaded from: http or https, as its digest comes from the catalog.
    pub url: String,
    /// Its size in bytes.
    pub size: u64,
    /// Its SHA-1.
    pub digest: Digest,
}

impl Esd {
    /// Its name in the cache, `<sha1>.esd`: the same file is never downloaded twice.
    #[must_use]
    pub fn cache_name(&self) -> String {
        match &self.digest {
            Digest::Sha1(d) | Digest::Sha256(d) => format!("{d}.esd"),
        }
    }
}

/// A file `twin` pins with its address, size and SHA-256.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pinned {
    /// Where it is downloaded from.
    pub url: &'static str,
    /// Its size in bytes.
    pub size: u64,
    /// Its SHA-256.
    pub sha256: &'static str,
}

impl Pinned {
    /// Its digest.
    #[must_use]
    pub fn digest(&self) -> Digest {
        Digest::Sha256(self.sha256.into())
    }
}

/// Microsoft's Windows 11 25H2 Arm64 ISO, English (United States).
pub const STATIC_ISO: Pinned = Pinned {
    url: "https://software-static.download.prss.microsoft.com/dbazure/888969d5-f34g-4e03-ac9d-1f9786c66749/26200.6584.250915-1905.25h2_ge_release_svc_refresh_CLIENT_CONSUMER_a64fre_en-us.iso",
    size: 7_299_147_776,
    sha256: "32cde0071ed8086b29bb6c8c3bf17ba9e3cdf43200537434a811a9b6cc2711a1",
};

/// The pinned ISO a language may fall back to when Microsoft's catalog does not answer.
#[must_use]
pub fn fallback(lang: &Lang) -> Option<Pinned> {
    (lang == &Lang::en_us()).then_some(STATIC_ISO)
}

/// A catalog's address: https, or plain http from this Mac's loopback.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogUrl(String);

impl CatalogUrl {
    /// Microsoft's own.
    #[must_use]
    pub fn microsoft() -> Self {
        Self(MICROSOFT_CATALOG.into())
    }

    /// Reads an address (`$TWIN_WINDOWS_CATALOG`).
    ///
    /// # Errors
    /// `engine` for any other scheme, a remote plain-http host, or an address with a user.
    pub fn parse(text: &str) -> Result<Self, Failure> {
        let refuse = || {
            Failure::new(
                Code::Engine,
                format!("catalog {text:?}: over https, or http from 127.0.0.1, localhost or [::1]"),
            )
        };
        let (rest, https) = match (text.strip_prefix("https://"), text.strip_prefix("http://")) {
            (Some(r), _) => (r, true),
            (None, Some(r)) => (r, false),
            (None, None) => return Err(refuse()),
        };
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let host = match authority.strip_prefix("[::1]") {
            Some(port) if port.is_empty() || port.starts_with(':') => "[::1]",
            Some(_) => return Err(refuse()),
            None => authority.split(':').next().unwrap_or_default(),
        };
        let clean = !authority.contains('@')
            && !host.is_empty()
            && text.bytes().all(|b| b.is_ascii_graphic());
        let local = matches!(host, "127.0.0.1" | "localhost" | "[::1]");
        if clean && (https || local) {
            Ok(Self(text.into()))
        } else {
            Err(refuse())
        }
    }

    /// The address.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether it is Microsoft's own, the only catalog the pinned ISO stands in for.
    #[must_use]
    pub fn is_microsoft(&self) -> bool {
        self.0 == MICROSOFT_CATALOG
    }
}

/// What a catalog download holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogForm {
    /// A cabinet holding `products.xml` (Microsoft's).
    Cab,
    /// `products.xml` itself.
    Xml,
}

impl CatalogForm {
    /// Tells them apart by the cabinet's signature.
    #[must_use]
    pub fn sniff(bytes: &[u8]) -> Self {
        if bytes.starts_with(b"MSCF") {
            Self::Cab
        } else {
            Self::Xml
        }
    }
}

/// One `<File>` of the catalog, its fields as written.
struct Entry {
    arch: String,
    edition: String,
    lang: String,
    url: String,
    size: String,
    sha1: String,
}

/// Reads every `<File>` of `products.xml`, tags matched by local name in any case.
fn entries(xml: &str) -> Result<Vec<Entry>, Failure> {
    let doc = roxmltree::Document::parse(xml)
        .map_err(|e| Failure::new(Code::Engine, format!("the catalog is no XML: {e}")))?;
    let named = |n: &roxmltree::Node<'_, '_>, name: &str| {
        n.is_element() && n.tag_name().name().eq_ignore_ascii_case(name)
    };
    Ok(doc
        .descendants()
        .filter(|n| named(n, "file"))
        .map(|f| {
            let field = |name: &str| {
                f.children()
                    .find(|c| named(c, name))
                    .and_then(|c| c.text())
                    .map(|t| t.trim().to_owned())
                    .unwrap_or_default()
            };
            Entry {
                arch: field("architecture"),
                edition: field("edition"),
                lang: field("languagecode").to_ascii_lowercase(),
                url: field("filepath"),
                size: field("size"),
                sha1: field("sha1"),
            }
        })
        .collect())
}

/// The Arm64 consumer ESD in `lang`.
///
/// # Errors
/// `engine` for text that is no catalog, a catalog with no Arm64 consumer file, or a file whose
/// address, size or SHA-1 is not sound; `usage` for a language the catalog lacks, naming those it
/// has.
pub fn pick(xml: &str, lang: &Lang) -> Result<Esd, Failure> {
    let all = entries(xml)?;
    let consumer: Vec<&Entry> = all
        .iter()
        .filter(|e| {
            e.arch.eq_ignore_ascii_case("arm64") && e.edition.eq_ignore_ascii_case(CONSUMER)
        })
        .collect();
    if consumer.is_empty() {
        return Err(Failure::new(
            Code::Engine,
            "the catalog has no Arm64 file of the consumer editions",
        ));
    }
    let Some(entry) = consumer.iter().find(|e| e.lang == lang.as_str()) else {
        let there: BTreeSet<&str> = consumer.iter().map(|e| e.lang.as_str()).collect();
        let there: Vec<&str> = there.into_iter().collect();
        return Err(Failure::usage(format!(
            "the catalog has no Windows in {}; it has {}",
            lang.as_str(),
            there.join(", ")
        )));
    };
    sound(entry)
}

/// The entry's file, once its address, size and digest are sound.
fn sound(e: &Entry) -> Result<Esd, Failure> {
    let bad = |what: &str| Failure::new(Code::Engine, format!("the catalog's file has {what}"));
    let web = e.url.starts_with("https://") || e.url.starts_with("http://");
    if !web || !e.url.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(bad("no http or https address"));
    }
    let size = e
        .size
        .parse::<u64>()
        .ok()
        .filter(|s| *s > 0)
        .ok_or_else(|| bad("no size"))?;
    if e.sha1.len() != 40 || !e.sha1.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(bad("no SHA-1"));
    }
    Ok(Esd {
        url: e.url.clone(),
        size,
        digest: Digest::Sha1(e.sha1.to_ascii_lowercase()),
    })
}

#[cfg(test)]
#[path = "win_catalog_tests.rs"]
mod tests;
