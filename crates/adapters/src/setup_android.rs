//! What an Android twin needs (docs/CONTRACT.md T60, T69): a device of the person's own SDK, which
//! is used as it is, or else Google's emulator, adb and Android itself in twin's home and a phone
//! made from them. No Android Studio and no Java.

use crate::android_own::AndroidOwn;
use crate::android_sdk::{self, DEVICE};
use crate::setup::{Asked, Needs, Progress, room};
use crate::twins::Twins;
use std::time::Duration;
use twin_core::android_packages::{
    EMULATOR, LICENSES, PHONE_ROOM, PLATFORM_TOOLS, Package, SYSTEM, SYSTEM_NAME,
};
use twin_core::code::{Code, Failure};
use twin_core::record::{EngineKind, Os};
use twin_core::setup::{Load, Setup, Step};

/// The steps' names for programs.
const TOOLS: &str = "tools";
const SYSTEM_STEP: &str = "system";
const PHONE: &str = "phone";

/// The packages of each step that downloads.
const TOOLS_OF: &[Package] = &[EMULATOR, PLATFORM_TOOLS];
const SYSTEM_OF: &[Package] = &[SYSTEM];

pub(crate) struct Android;

/// The bytes of `packages` that are here and in all.
fn load(own: &AndroidOwn, packages: &[Package]) -> Load {
    Load::Bytes {
        received: packages.iter().map(|p| own.here(p)).sum(),
        size: packages.iter().map(|p| p.size).sum(),
    }
}

/// What the disk must hold before the first byte comes: all that is missing, and the phone's own disk
/// as it first starts. Said here, so nobody waits for gigabytes to learn that the phone will not boot.
fn needed(own: &AndroidOwn) -> u64 {
    let all = TOOLS_OF.iter().chain(SYSTEM_OF);
    let missing: Vec<&Package> = all.filter(|p| !own.has(p)).collect();
    // The zip goes once its package is unpacked, so the largest is there beside all the rest.
    let zips = missing.iter().map(|p| p.size).max().unwrap_or(0);
    let unpacked: u64 = missing.iter().map(|p| p.unpacked).sum();
    zips.saturating_add(unpacked).saturating_add(PHONE_ROOM)
}

/// Brings `packages` as step `id`.
fn bring(
    own: &AndroidOwn,
    (id, packages): (&'static str, &[Package]),
    progress: &Progress<'_>,
) -> Result<(), Failure> {
    let hold = own.hold(&mut |words| progress.said(id, words))?;
    let missing: Vec<&Package> = packages.iter().filter(|p| !own.has(p)).collect();
    room(own.cache(), needed(own))?;
    for p in missing {
        let others: u64 = packages
            .iter()
            .filter(|o| o.file != p.file)
            .map(|o| own.here(o))
            .sum();
        own.bring(
            p,
            &hold,
            &|words| progress.said(id, words),
            &mut |have, _| {
                progress.go_on(id, |s| {
                    if let Load::Bytes { received, .. } = &mut s.load {
                        *received = others.saturating_add(have);
                    }
                    s.said = (have == p.size).then(|| "checking it".to_owned());
                });
            },
        )?;
    }
    Ok(())
}

impl Twins {
    /// The Android twins whose system no SDK of this Mac holds any more, with that system.
    pub(crate) fn android_lost(&self) -> Vec<(String, String)> {
        let own = android_sdk::own(self.store.home());
        let twins = self.store.list().unwrap_or_default();
        twins
            .into_iter()
            .flatten()
            .filter(|r| r.engine == EngineKind::Emulator)
            .filter_map(|r| {
                let avd = self.store.dir(&r.name).join(format!("vm/{DEVICE}.avd"));
                let system = android_sdk::system_of(&avd)?;
                (!android_sdk::is_whole(&own, &avd)).then(|| (r.name.as_str().to_owned(), system))
            })
            .collect()
    }
}

impl Needs for Android {
    fn look(&self, twins: &Twins, _: Duration) -> Setup {
        let own = AndroidOwn::new(twins.store.home());
        // A twin made of the system twin brought needs it, whatever else the person has.
        let owed = twins.android_lost().iter().any(|(_, s)| s == SYSTEM.at);
        let theirs = !owed && android_sdk::persons_device().is_some();
        let done = |packages: &[Package]| theirs || packages.iter().all(|p| own.has(p));
        let load = |packages: &[Package]| {
            if theirs {
                Load::None
            } else {
                load(&own, packages)
            }
        };
        Setup {
            os: Os::Android,
            licenses: LICENSES,
            steps: vec![
                Step::new(TOOLS, "Android tools", done(TOOLS_OF), load(TOOLS_OF)),
                Step::new(SYSTEM_STEP, SYSTEM_NAME, done(SYSTEM_OF), load(SYSTEM_OF)),
                Step::new(PHONE, "The phone", theirs || own.has_phone(), Load::None),
            ],
        }
    }

    fn refuse(&self, twins: &Twins, asked: &Asked<'_>) -> Result<(), Failure> {
        let own = AndroidOwn::new(twins.store.home());
        if asked.accept || own.accepted() {
            return Ok(());
        }
        let names: Vec<String> = LICENSES
            .iter()
            .map(|l| format!("{} ({})", l.name, l.url))
            .collect();
        Err(Failure::new(
            Code::Consent,
            format!(
                "Google's Android comes under terms that are yours to accept: {}; \
                 `twin setup android --accept-licenses` says that you do",
                names.join(" and ")
            ),
        ))
    }

    fn bring(
        &self,
        twins: &mut Twins,
        asked: &Asked<'_>,
        progress: &Progress<'_>,
    ) -> Result<(), Failure> {
        let own = AndroidOwn::new(twins.store.home());
        if asked.accept {
            own.accept()?;
        }
        for step in [(TOOLS, TOOLS_OF), (SYSTEM_STEP, SYSTEM_OF)] {
            progress.step(step.0, || bring(&own, step, progress))?;
        }
        progress.step(PHONE, || own.make_phone())
    }
}
