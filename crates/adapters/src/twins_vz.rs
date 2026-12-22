//! The operations of twins and images of this Mac (docs/CONTRACT.md T12): making a twin from
//! an image, another twin or a Tart VM, on the engine its OS runs on; starting and stopping it;
//! the runner's own entry; keeping images.

use crate::engine::{Down, Source, Up, for_kind, source};
use crate::twins::Twins;
use crate::vm_store;
use crate::vz_runner::{self, Options};
use std::fs;
use std::path::PathBuf;
use twin_core::bundle::{Bundle, RunRecord, Size};
use twin_core::code::{Code, Failure};
use twin_core::name::TwinName;
use twin_core::record::{EngineKind, Os, Record};
use twin_core::url::{AgentUrl, ScreenUrl};

/// Where a `vz` twin's screen is said to be before its first run; the runner writes the real one.
const NOT_YET: &str = "vnc://127.0.0.1:5900";

impl Twins {
    fn bundle_of(&self, from: &str) -> Result<Source, Failure> {
        source(from, &self.store.images(), &self.store.twins())
    }

    /// Makes a `vz` twin from `from`: an image, a twin, or a Tart VM folder, at `size` where it
    /// names one. Nothing is recorded when it fails.
    ///
    /// # Errors
    /// `invalid_name`, `exists`, `not_found`, `engine` for a folder that is no VM image, `usage`
    /// for a size below the least.
    pub fn create(&self, name: &str, from: &str, size: Size) -> Result<Record, Failure> {
        let name = TwinName::parse(name)?;
        let src = self.bundle_of(from)?;
        // The OS picks the engine (§1): a Tart VM is always a `vz` machine.
        let kind = match &src {
            Source::Bundle(p) => vm_store::read(p)?.platform.engine(),
            Source::Tart(_) => EngineKind::Vz,
        };
        let engine = for_kind(kind);
        let dir = self.store.dir(&name);
        let vm = engine.bundle(&dir);
        let mut rec = Record {
            name,
            engine: kind,
            os: Os::Macos,
            screen: ScreenUrl::parse(NOT_YET)?,
            agent: engine
                .agent_before_run(&dir)
                .map(|a| AgentUrl::parse(&a))
                .transpose()?,
        };
        self.store.create(&rec)?;
        let made = match src {
            Source::Bundle(p) => engine.clone_bundle(&p, &vm, size).and_then(|b| {
                crate::vz_warm::offer(&p, &vm, &b)?;
                Ok(b)
            }),
            Source::Tart(p) => vm_store::import_tart(&p, &vm, size),
        };
        // The guest's OS is the bundle's; where it came from goes to `list` and `show` (T40).
        let made = made.and_then(|b| {
            rec.os = b.os();
            self.store.save(&rec)?;
            fs::write(vm.join(vm_store::ORIGIN), format!("{from}\n"))
                .map_err(|e| Failure::new(Code::Engine, format!("cannot write the origin: {e}")))
        });
        if let Err(e) = made {
            let _ = fs::remove_dir_all(&dir);
            return Err(e);
        }
        Ok(rec)
    }

    /// Starts a twin through its engine.
    ///
    /// # Errors
    /// `not_found`, or the engine's failure.
    pub fn up(&self, name: &str, how: &Up) -> Result<(), Failure> {
        let r = self.record(name)?;
        for_kind(r.engine).up(&r, &self.store.dir(&r.name), how)
    }

    /// Stops a twin through its engine.
    ///
    /// # Errors
    /// `not_found`, or the engine's failure.
    pub fn down(&mut self, name: &str, how: Down) -> Result<(), Failure> {
        let r = self.record(name)?;
        self.forget_session(name);
        for_kind(r.engine).down(&r, &self.store.dir(&r.name), how)
    }

    /// Runs twin `name`'s machine in this process until it stops (`twin run`), as its engine does.
    ///
    /// # Errors
    /// `not_found`, `unsupported` for an engine that runs no machine here, or the runner's failure.
    pub fn run_any(
        home: PathBuf,
        name: &str,
        opts: Options,
        ready: impl FnOnce(&RunRecord) -> Result<(), Failure> + Send + 'static,
    ) -> Result<(), Failure> {
        let rec = Self::new(home.clone()).record(name)?;
        for_kind(rec.engine).run(home, &rec, opts, Box::new(ready))
    }

    /// Runs a `vz` twin's machine in this process until it stops (`twin run`): the runner. Once
    /// it runs, the twin's record gets this run's endpoints and `ready` hears them.
    ///
    /// # Errors
    /// `not_found`, `unsupported` for another engine, or the runner's failure.
    pub fn run(
        &self,
        name: &str,
        opts: Options,
        ready: impl FnOnce(&RunRecord) -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        let r = self.record(name)?;
        if r.engine != EngineKind::Vz {
            return Err(Failure::new(
                Code::Unsupported,
                format!("{name} is not a vz twin"),
            ));
        }
        let dir = self.store.dir(&r.name).join("vm");
        vz_runner::run(&dir, opts, |run| {
            let rec = Record {
                screen: ScreenUrl::parse(&run.screen)?,
                agent: Some(AgentUrl::parse(&run.agent)?),
                ..r.clone()
            };
            self.store.save(&rec)?;
            ready(run)
        })
    }

    /// Runs a `vz` twin's machine until it stops, from the process's main thread: the machine
    /// lives on the main queue, so this thread serves the run loop while the runner works on
    /// another (see `twin_vz::run_on_main`).
    ///
    /// # Errors
    /// As `run`.
    pub fn run_from_main(
        home: PathBuf,
        name: String,
        opts: Options,
        ready: impl FnOnce(&RunRecord) -> Result<(), Failure> + Send + 'static,
    ) -> Result<(), Failure> {
        twin_vz::run_on_main(move || Self::new(home).run(&name, opts, ready))
            .map_err(|e| Failure::new(Code::Engine, e.to_string()))?
    }

    fn image_dir(&self, name: &str) -> Result<PathBuf, Failure> {
        Ok(self.store.images().join(TwinName::parse(name)?.as_str()))
    }

    /// Makes image `name` from an image, a stopped twin, or a Tart VM folder, at `size` where it
    /// names one: an image of another size costs no disk.
    ///
    /// # Errors
    /// `invalid_name`, `exists`, `not_found`, `engine`, `usage` for a size below the least.
    pub fn image_make(&self, name: &str, from: &str, size: Size) -> Result<Bundle, Failure> {
        let to = self.image_dir(name)?;
        fs::create_dir_all(self.store.images()).map_err(|e| {
            Failure::new(Code::Engine, format!("cannot make the images' folder: {e}"))
        })?;
        match self.bundle_of(from)? {
            Source::Bundle(p) => {
                for_kind(vm_store::read(&p)?.platform.engine()).clone_bundle(&p, &to, size)
            }
            Source::Tart(p) => vm_store::import_tart(&p, &to, size),
        }
    }

    /// Every image with its bundle, sorted by name.
    #[must_use]
    pub fn images(&self) -> Vec<(String, Bundle)> {
        let mut out: Vec<(String, Bundle)> = fs::read_dir(self.store.images())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let n = e.file_name().into_string().ok()?;
                let b = vm_store::read(&e.path()).ok()?;
                Some((n, b))
            })
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// Removes an image; the twins made from it keep their clones.
    ///
    /// # Errors
    /// `invalid_name`, `not_found`, `engine`.
    pub fn image_remove(&self, name: &str) -> Result<(), Failure> {
        let dir = self.image_dir(name)?;
        vm_store::read(&dir)?;
        fs::remove_dir_all(&dir)
            .map_err(|e| Failure::new(Code::Engine, format!("cannot remove {name}: {e}")))
    }
}
