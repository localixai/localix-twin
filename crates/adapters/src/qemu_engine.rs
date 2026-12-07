//! The `qemu` engine (docs/CONTRACT.md T62-T64): a twin is a QEMU machine of this Mac, its files
//! beside `twin.json`. `up` starts a runner (`twin run <name>`, `qemu_runner`) as `vz` does, and
//! `down` asks it through its control socket; the state is whether a live runner holds the
//! machine. Readiness (T57) is the guest's announcement, then the agent's `ready` answer.

use crate::engine::{Down, Engine, OnRun, TwinState, Up};
use crate::qemu_store::{self, BOOTED, SUSPENDED};
use crate::twins::Twins;
use crate::vz_runner::{Command, Options, control};
use crate::{vm_store, vz_facts, vz_ready};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::Duration;
use twin_core::bundle::{Bundle, Size};
use twin_core::code::{Code, Failure};
use twin_core::details::Machine;
use twin_core::ready::{AgentReady, Facts, Verdict, Want, at_deadline, decide};
use twin_core::record::{EngineKind, Record};
use twin_core::url::AgentUrl;

/// QEMU on Apple's Hypervisor framework on this Mac.
pub struct Qemu;

impl Engine for Qemu {
    fn kind(&self) -> EngineKind {
        EngineKind::Qemu
    }

    fn state(&self, _: &Record, dir: &Path, _: bool) -> TwinState {
        if vm_store::running(dir).is_some() {
            TwinState::Running
        } else {
            TwinState::Stopped
        }
    }

    fn machine(&self, _: &Record, dir: &Path) -> Option<Machine> {
        // A state waits when the next start loads one: its own, or a clone's first `ready`.
        let saved = dir.join(SUSPENDED).exists() || !dir.join(BOOTED).exists();
        Some(vz_facts::machine_in(dir, dir, qemu_store::DISK, saved))
    }

    fn up(&self, rec: &Record, dir: &Path, how: &Up) -> Result<(), Failure> {
        vm_store::read(dir)?;
        if vm_store::running(dir).is_some() {
            return Ok(());
        }
        crate::vz_engine::start_runner(rec, dir, how)
    }

    fn down(&self, _: &Record, dir: &Path, how: Down) -> Result<(), Failure> {
        vm_store::read(dir)?;
        if vm_store::running(dir).is_none() {
            return Ok(());
        }
        control(
            dir,
            match how {
                Down::Stop => Command::Stop,
                Down::Suspend => Command::Suspend,
                Down::Kill => Command::Kill,
            },
        )
    }

    fn bundle(&self, dir: &Path) -> PathBuf {
        dir.to_path_buf()
    }

    fn clone_bundle(&self, from: &Path, to: &Path, size: Size) -> Result<Bundle, Failure> {
        qemu_store::clone(from, to, size)
    }

    fn run(
        &self,
        home: PathBuf,
        rec: &Record,
        opts: Options,
        on_run: OnRun,
    ) -> Result<(), Failure> {
        let twins = Twins::new(home);
        let dir = twins.store.dir(&rec.name);
        crate::qemu_runner::run(&dir, &opts, |run| {
            let saved = Record {
                screen: twin_core::url::ScreenUrl::parse(&run.screen)?,
                agent: Some(AgentUrl::parse(&run.agent)?),
                ..rec.clone()
            };
            twins.store.save(&saved)?;
            on_run(run)
        })
    }

    /// The announcement, then one `ready` asked of the agent for the time left (T57, T64).
    fn wait_ready(
        &self,
        twins: &Twins,
        rec: &Record,
        within: Duration,
    ) -> Result<Option<AgentReady>, Failure> {
        let start = crate::clock::now();
        let dir = twins.store.dir(&rec.name);
        let want = Want::WINDOWS;
        let mut facts = Facts {
            announced: vz_ready::announced(&dir, within)?,
            agent: None,
            screen_drawn: false,
        };
        if facts.announced {
            let left = within.saturating_sub(crate::clock::now().saturating_duration_since(start));
            let port = match &rec.agent {
                Some(AgentUrl::Tcp { port, .. }) => *port,
                Some(AgentUrl::Unix { .. } | AgentUrl::Vsock { .. }) | None => {
                    return Err(Failure::new(Code::Engine, "the twin's agent has no port"));
                }
            };
            let ask = json!({ "op": "ready", "timeoutMs": u64::try_from(left.as_millis()).unwrap_or(u64::MAX) });
            let answer = crate::qemu_agent::ask(port, &qemu_store::token(&dir)?, ask, left + ASK)?;
            facts.agent = Some(AgentReady::from_answer(&answer)?);
        }
        let verdict = decide(&want, &facts);
        at_deadline(&verdict)?;
        match (verdict, facts.agent) {
            (Verdict::Ready, Some(a)) => Ok(Some(a)),
            (_, _) => Err(Failure::new(
                Code::Engine,
                "ready without the agent's answer",
            )),
        }
    }
}

/// How much longer than the time left the agent's answer may take to arrive.
const ASK: Duration = Duration::from_secs(5);
