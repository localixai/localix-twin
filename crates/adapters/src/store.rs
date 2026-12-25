//! The records on disk (docs/CONTRACT.md T2-T4): `<home>/twins/<name>/twin.json`, created only
//! when the directory could be made (so one of two racing creators wins), written to a temporary
//! file and renamed into place (so a reader never sees half a record).

use std::fs;
use std::io::{ErrorKind, Write as _};
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
use twin_core::code::{Code, Failure};
use twin_core::details::Broken;
use twin_core::geometry::Shot;
use twin_core::name::TwinName;
use twin_core::record::Record;

const RECORD: &str = "twin.json";
const LAST_SHOT: &str = "last-shot.json";
/// Where `twin` last put a twin's pointer, so a glide starts there (T46).
const LAST_POINTER: &str = "last-pointer.json";

/// A folder only its owner may enter: a running twin's record holds its screen's password.
const PRIVATE_FOLDER: u32 = 0o700;
/// A file only its owner reads, for the same reason.
const PRIVATE_FILE: u32 = 0o600;

/// Closes the default home to everybody else (T2), as an older `twin` left it open. For a home
/// the person named with `TWIN_HOME` this is never called: its mode is theirs.
pub fn close_default_home(home: &Path) {
    // Best effort: a file system without modes is no reason to refuse a command.
    if let Ok(at) = fs::metadata(home)
        && at.permissions().mode() & 0o077 != 0
    {
        let _ = fs::set_permissions(home, fs::Permissions::from_mode(PRIVATE_FOLDER));
    }
}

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

    /// Makes the home when it is missing, its user's alone (T2); one that exists keeps its mode.
    ///
    /// # Errors
    /// `engine` when the disk refuses.
    pub fn make_home(&self) -> Result<(), Failure> {
        let failed = |e: std::io::Error| io("cannot make", &self.home, &e);
        if let Some(parent) = self.home.parent() {
            fs::create_dir_all(parent).map_err(failed)?;
        }
        match fs::DirBuilder::new()
            .mode(PRIVATE_FOLDER)
            .create(&self.home)
        {
            Err(e) if e.kind() != ErrorKind::AlreadyExists => Err(failed(e)),
            Ok(()) | Err(_) => Ok(()),
        }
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
        self.make_home()?;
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
        write_private(&dir.join(RECORD), record.to_text().as_bytes())
    }

    /// Rewrites an existing twin's record (a runner does, with the endpoints of this run).
    ///
    /// # Errors
    /// `engine` when the disk refuses.
    pub fn save(&self, record: &Record) -> Result<(), Failure> {
        write_private(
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
        match read_private(&path) {
            Ok(text) => Record::from_json(&text, name.as_str()),
            Err(e) if e.kind() == ErrorKind::NotFound => Err(Failure::new(
                Code::NotFound,
                format!("no twin named {name}"),
            )),
            Err(e) => Err(io("cannot read", &path, &e)),
        }
    }

    /// Every twin, sorted by name: its record, or why that cannot be read, so one bad record
    /// hides no other twin (T6). A directory still being made (no record yet) is skipped.
    ///
    /// # Errors
    /// `engine` when the twins' folder cannot be read.
    pub fn list(&self) -> Result<Vec<Result<Record, Broken>>, Failure> {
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
        Ok(names
            .into_iter()
            .map(|n| {
                read_private(&twins.join(&n).join(RECORD))
                    .map_err(|e| io("cannot read", &twins.join(&n), &e))
                    .and_then(|text| Record::from_json(&text, &n))
                    .map_err(|e| Broken {
                        name: n,
                        why: e.message,
                    })
            })
            .collect())
    }

    /// Removes a twin's directory, whatever its record says.
    ///
    /// # Errors
    /// `engine` when the disk refuses.
    pub fn remove(&self, name: &TwinName) -> Result<(), Failure> {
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
    replace(path, bytes, 0o666)
}

/// As `write_atomic`, a file only its owner reads: a record with a screen's password.
///
/// # Errors
/// `engine` when the disk refuses.
pub fn write_private(path: &Path, bytes: &[u8]) -> Result<(), Failure> {
    replace(path, bytes, PRIVATE_FILE)
}

/// Reads what [`write_private`] writes, and closes a file an older `twin` left open to everybody
/// (T2): an attached twin's record is never written again.
///
/// # Errors
/// As the file system gives it.
pub fn read_private(path: &Path) -> std::io::Result<String> {
    let file = fs::File::open(path)?;
    // Best effort, as for the home: the record is read either way.
    if file.metadata()?.permissions().mode() & 0o077 != 0 {
        let _ = file.set_permissions(fs::Permissions::from_mode(PRIVATE_FILE));
    }
    std::io::read_to_string(file)
}

fn replace(path: &Path, bytes: &[u8], mode: u32) -> Result<(), Failure> {
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(mode)
        .open(&tmp)
        .and_then(|mut f| f.write_all(bytes))
        .map_err(|e| io("cannot write", &tmp, &e))?;
    fs::rename(&tmp, path).map_err(|e| io("cannot rename into", path, &e))
}
