//! A style plan (docs/CONTRACT.md T28): the steps a profile becomes for one guest OS, in a fixed
//! order, each a program and its arguments or a file put in, never a shell string built from
//! profile text. What differs per OS is an `OsStyle` strategy; a new OS is a new strategy.

use crate::code::{Code, Failure};
use crate::profile::{Appearance, Dock, Profile, Resolution, Wallpaper};
use crate::record::Os;
use serde_json::{Value, json};

/// Where a file put in comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A solid colour `twin` renders to a PNG.
    Color(String),
    /// A file on the host.
    Path(String),
}

/// What one step does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Runs a program with these arguments.
    Argv(Vec<String>),
    /// Puts a file in at a guest path.
    Put {
        /// The bytes' source.
        source: Source,
        /// The guest path.
        to: String,
    },
}

/// One step of a plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// A short id, unique in the plan.
    pub id: String,
    /// What it does, for a person.
    pub what: String,
    /// The action.
    pub action: Action,
}

impl Step {
    /// A step that runs `argv`.
    #[must_use]
    pub fn run(id: &str, what: &str, argv: &[&str]) -> Self {
        Self {
            id: id.to_owned(),
            what: what.to_owned(),
            action: Action::Argv(argv.iter().map(|s| (*s).to_owned()).collect()),
        }
    }

    /// The step as JSON: `{id, what, argv}` or `{id, what, put}`.
    #[must_use]
    pub fn to_json(&self) -> Value {
        match &self.action {
            Action::Argv(argv) => json!({ "id": self.id, "what": self.what, "argv": argv }),
            Action::Put {
                source: Source::Color(c),
                to,
            } => {
                json!({ "id": self.id, "what": self.what, "put": { "color": c, "to": to } })
            }
            Action::Put {
                source: Source::Path(p),
                to,
            } => {
                json!({ "id": self.id, "what": self.what, "put": { "from": p, "to": to } })
            }
        }
    }
}

/// The unsupported failure for a field, naming it.
#[must_use]
pub fn unsupported(os: Os, field: &str) -> Failure {
    Failure::new(
        Code::Unsupported,
        format!("{field} is not supported on {}", os.as_str()),
    )
}

/// What one guest OS does for each field. A field an OS cannot do keeps the default: `unsupported`.
pub trait OsStyle {
    /// The OS.
    fn os(&self) -> Os;
    /// Installs packages.
    ///
    /// # Errors
    /// `unsupported` when the OS cannot.
    fn packages(&self, names: &[String]) -> Result<Vec<Step>, Failure>;
    /// Dark or light.
    ///
    /// # Errors
    /// `unsupported` when the OS cannot.
    fn appearance(&self, _: Appearance) -> Result<Vec<Step>, Failure> {
        Err(unsupported(self.os(), "appearance"))
    }
    /// The accent colour.
    ///
    /// # Errors
    /// `unsupported` when the OS cannot, `usage` for an unknown colour.
    fn accent(&self, _: &str) -> Result<Vec<Step>, Failure> {
        Err(unsupported(self.os(), "accent"))
    }
    /// The wallpaper.
    ///
    /// # Errors
    /// `unsupported` when the OS cannot.
    fn wallpaper(&self, _: &Wallpaper) -> Result<Vec<Step>, Failure> {
        Err(unsupported(self.os(), "wallpaper"))
    }
    /// The dock.
    ///
    /// # Errors
    /// `unsupported` when the OS cannot.
    fn dock(&self, _: Dock) -> Result<Vec<Step>, Failure> {
        Err(unsupported(self.os(), "dock"))
    }
    /// Desktop icons.
    ///
    /// # Errors
    /// `unsupported` when the OS cannot.
    fn desktop_icons(&self, _: bool) -> Result<Vec<Step>, Failure> {
        Err(unsupported(self.os(), "desktopIcons"))
    }
    /// The menu bar clock.
    ///
    /// # Errors
    /// `unsupported` when the OS cannot.
    fn menu_bar_clock(&self, _: bool) -> Result<Vec<Step>, Failure> {
        Err(unsupported(self.os(), "menuBarClock"))
    }
    /// The resolution.
    ///
    /// # Errors
    /// `unsupported` when the OS cannot.
    fn resolution(&self, _: Resolution) -> Result<Vec<Step>, Failure> {
        Err(unsupported(self.os(), "resolution"))
    }
    /// Services the ready image turned off, turned back on (T45).
    ///
    /// # Errors
    /// `unsupported` when the OS cannot.
    fn services(&self, _: &[String]) -> Result<Vec<Step>, Failure> {
        Err(unsupported(self.os(), "services"))
    }
}

/// The plan of `profile` for the OS of `style`.
///
/// # Errors
/// The first field the OS cannot do (`unsupported`) or a bad value (`usage`).
pub fn build(style: &dyn OsStyle, p: &Profile) -> Result<Vec<Step>, Failure> {
    let mut steps = Vec::new();
    for (i, f) in p.files.iter().enumerate() {
        steps.push(Step {
            id: format!("files-{}", i + 1),
            what: format!("copy {} to {}", f.from, f.to),
            action: Action::Put {
                source: Source::Path(f.from.clone()),
                to: f.to.clone(),
            },
        });
    }
    if !p.packages.is_empty() {
        steps.extend(style.packages(&p.packages)?);
    }
    if let Some(a) = p.appearance {
        steps.extend(style.appearance(a)?);
    }
    if let Some(a) = &p.accent {
        steps.extend(style.accent(a)?);
    }
    if let Some(w) = &p.wallpaper {
        steps.extend(style.wallpaper(w)?);
    }
    if let Some(d) = p.dock {
        steps.extend(style.dock(d)?);
    }
    if let Some(v) = p.desktop_icons {
        steps.extend(style.desktop_icons(v)?);
    }
    if let Some(v) = p.menu_bar_clock {
        steps.extend(style.menu_bar_clock(v)?);
    }
    if let Some(r) = p.resolution {
        steps.extend(style.resolution(r)?);
    }
    if !p.services.is_empty() {
        steps.extend(style.services(&p.services)?);
    }
    for (i, argv) in p.run.iter().enumerate() {
        steps.push(Step {
            id: format!("run-{}", i + 1),
            what: format!("run {}", argv.join(" ")),
            action: Action::Argv(argv.clone()),
        });
    }
    Ok(steps)
}

/// A plan as JSON: `{os, steps}`.
#[must_use]
pub fn to_json(os: Os, steps: &[Step]) -> Value {
    json!({ "os": os.as_str(), "steps": steps.iter().map(Step::to_json).collect::<Vec<_>>() })
}

/// A wallpaper file's extension: the host file's, letters and digits only, else `png`.
#[must_use]
pub fn image_extension(path: &str) -> String {
    let ext = path
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    if !ext.is_empty()
        && ext.len() <= 5
        && ext.chars().all(|c| c.is_ascii_alphanumeric())
        && !ext.contains('/')
    {
        ext
    } else {
        "png".to_owned()
    }
}
