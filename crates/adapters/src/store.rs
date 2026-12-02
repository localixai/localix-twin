//! The records on disk (docs/CONTRACT.md T2-T4): `<home>/twins/<name>/twin.json`, created only
//! when the directory could be made (so one of two racing creators wins), written to a temporary
//! file and renamed into place (so a reader never sees half a record).

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use twin_core::code::{Code, Failure};
use twin_core::geometry::Shot;
use twin_core::name::TwinName;
use twin_core::record::Record;

const RECORD: &str = "twin.json";
const LAST_SHOT: &str = "last-shot.json";
/// Where `twin` last put a twin's pointer, so a glide starts there (T46).
const LAST_POINTER: &str = "last-pointer.json";

/// The home of every twin.
#[derive(Clone, Debug)]
pub struct Store {
    home: PathBuf,
}

fn io(what: &str, path: &Path, e: &std::io::Error) -> Failure {
    Failure::new(Code::Engine, format!("{what} {}: {e}", path.display()))
}

impl Store {
    /// The store at `home`; it is made on first write.
    #[must_use]
    pub const fn new(home: PathBuf) -> Self {
        Self { home }
    }

    /// The folder everything is kept in.
    #[must_use]
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// Where the twins' folders are.
    #[must_use]
    pub fn twins(&self) -> PathBuf {
        self.home.join("twins")
    }

    /// Where the images (VM bundles to make twins from) are.
    #[must_use]
    pub fn images(&self) -> PathBuf {
        self.home.join("images")
    }

    /// Where downloads are kept to be used again (Apple's restore images).
    #[must_use]
    pub fn cache(&self) -> PathBuf {
        self.home.join("cache")
    }

    /// The directory of a twin.
    #[must_use]
    pub fn dir(&self, name: &TwinName) -> PathBuf {
        self.twins().join(name.as_str())
    }

    /// Records a new twin.
    ///
    /// # Errors
    /// `exists` when the name is taken, `engine` when the disk refuses.
    pub fn create(&self, record: &Record) -> Result<(), Failure> {
        let twins = self.twins();
        fs::create_dir_all(&twins).map_err(|e| io("cannot make", &twins, &e))?;
        let dir = self.dir(&record.name);
        match fs::create_dir(&dir) {
            Ok(()) => {}
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                return Err(Failure::new(
                    Code::Exists,
                    format!("a twin named {} exists", record.name),
                ));
            }
            Err(e) => return Err(io("cannot make", &dir, &e)),
        }
        write_atomic(&dir.join(RECORD), record.to_text().as_bytes())
    }

    /// Rewrites an existing twin's record (a runner does, with the endpoints of this run).
    ///
    /// # Errors
    /// `engine` when the disk refuses.
    pub fn save(&self, record: &Record) -> Result<(), Failure> {
        write_atomic(
            &self.dir(&record.name).join(RECORD),
            record.to_text().as_bytes(),
        )
    }

    /// A twin's record.
    ///
    /// # Errors
    /// `not_found`, or `engine` for a record that cannot be read.
    pub fn get(&self, name: &TwinName) -> Result<Record, Failure> {
        let path = self.dir(name).join(RECORD);
        match fs::read_to_string(&path) {
            Ok(text) => Record::from_json(&text, name.as_str()),
            Err(e) if e.kind() == ErrorKind::NotFound => Err(Failure::new(
                Code::NotFound,
                format!("no twin named {name}"),
            )),
            Err(e) => Err(io("cannot read", &path, &e)),
        }
    }

    /// Every twin, sorted by name. A directory still being made (no record yet) is skipped.
    ///
    /// # Errors
    /// `engine` for a record that cannot be read.
    pub fn list(&self) -> Result<Vec<Record>, Failure> {
        let twins = self.twins();
        let entries = match fs::read_dir(&twins) {
            Ok(e) => e,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(io("cannot read", &twins, &e)),
        };
        let mut names: Vec<String> = entries
            .filter_map(Result::ok)
            .filter(|e| e.path().join(RECORD).is_file())
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        names.sort();
        names
            .iter()
            .map(|n| {
                let text = fs::read_to_string(twins.join(n).join(RECORD))
                    .map_err(|e| io("cannot read", &twins.join(n), &e))?;
                Record::from_json(&text, n)
            })
            .collect()
    }

    /// Removes a twin's directory.
    ///
    /// # Errors
    /// `not_found`, or `engine` when the disk refuses.
    pub fn remove(&self, name: &TwinName) -> Result<(), Failure> {
        self.get(name)?;
        let dir = self.dir(name);
        fs::remove_dir_all(&dir).map_err(|e| io("cannot remove", &dir, &e))
    }

    /// Keeps the geometry of a twin's last screenshot, for clicks in its pixels.
    ///
    /// # Errors
    /// `engine` when the disk refuses.
    pub fn save_shot(&self, name: &TwinName, shot: &Shot) -> Result<(), Failure> {
        let text =
            serde_json::to_string(shot).map_err(|e| Failure::new(Code::Engine, e.to_string()))?;
        write_atomic(&self.dir(name).join(LAST_SHOT), text.as_bytes())
    }

    /// Keeps where the pointer was last put, in screen pixels.
    ///
    /// # Errors
    /// `engine` when the disk refuses.
    pub fn save_pointer(&self, name: &TwinName, at: (u16, u16)) -> Result<(), Failure> {
        write_atomic(
            &self.dir(name).join(LAST_POINTER),
            format!("[{},{}]", at.0, at.1).as_bytes(),
        )
    }

    /// Where the pointer was last put, if `twin` put it anywhere yet.
    #[must_use]
    pub fn last_pointer(&self, name: &TwinName) -> Option<(u16, u16)> {
        let text = fs::read_to_string(self.dir(name).join(LAST_POINTER)).ok()?;
        serde_json::from_str::<(u16, u16)>(&text).ok()
    }

    /// The geometry of a twin's last screenshot, if it has one.
    #[must_use]
    pub fn last_shot(&self, name: &TwinName) -> Option<Shot> {
        let text = fs::read_to_string(self.dir(name).join(LAST_SHOT)).ok()?;
        serde_json::from_str(&text).ok()
    }
}

/// Writes `bytes` to a temporary file beside `path`, then renames it into place.
///
/// # Errors
/// `engine` when the disk refuses.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), Failure> {
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    fs::write(&tmp, bytes).map_err(|e| io("cannot write", &tmp, &e))?;
    fs::rename(&tmp, path).map_err(|e| io("cannot rename into", path, &e))
}
