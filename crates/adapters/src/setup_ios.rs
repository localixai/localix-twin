//! What an iPhone twin needs (docs/CONTRACT.md T61, T69): Xcode, which Apple gives only to a person
//! signed in, so its step is theirs and is seen to be done by the app being there; its licence and
//! first launch, one administrator's word in the system's own dialog; and an iOS for its Simulator,
//! which Xcode downloads itself.

use crate::folder_watch::until;
use crate::setup::{Asked, Needs, Progress, room};
use crate::twins::Twins;
use crate::xcode::{Stands, Xcode, bring_ios, stands};
use std::path::{Path, PathBuf};
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_core::record::Os;
use twin_core::setup::{Act, License, Load, Setup, State, Step};

/// The steps' names for programs.
const XCODE: &str = "xcode";
const TERMS: &str = "terms";
const SYSTEM: &str = "system";

const LICENSES: &[License] = &[License {
    name: "Xcode and Apple SDKs Agreement",
    url: "https://www.apple.com/legal/sla/docs/xcode.pdf",
}];
const APP_STORE: Act = Act::Open {
    label: "Open the App Store",
    url: "macappstore://apps.apple.com/app/xcode/id497799835?mt=12",
};
const ALLOW: Act = Act::Admin { label: "Allow…" };

/// How long Xcode may take to say how it stands after something was done about it.
const ASK: Duration = Duration::from_secs(60);
/// What an iOS takes on the disk, about: Xcode says the size only as it downloads.
const IOS: u64 = 10_000_000_000;

pub(crate) struct Ios {
    xcode: Xcode,
    /// Where accepting the licence and the first launch leave their traces.
    traces: Vec<PathBuf>,
}

fn persons(s: &mut Step, act: Act, said: &str) {
    s.state = State::Person;
    s.act = Some(act);
    s.said = Some(said.to_owned());
}

fn xcode_wanted(s: &mut Step) {
    persons(
        s,
        APP_STORE,
        "get Xcode in the App Store: it goes on by itself",
    );
}

fn terms_wanted(s: &mut Step) {
    persons(s, ALLOW, "an administrator accepts Xcode's license, once");
}

impl Ios {
    pub(crate) fn here() -> Self {
        Self {
            xcode: Xcode::here(),
            traces: [
                "/Library/Preferences",
                "/Library/Developer",
                "/Library/Developer/PrivateFrameworks",
                "/private/var/db/receipts",
            ]
            .map(PathBuf::from)
            .to_vec(),
        }
    }

    fn state(&self, within: Duration) -> Setup {
        let developer = self.xcode.developer().ok();
        let Stands { accepted, runs_ios } = developer.as_deref().map_or(
            Stands {
                accepted: false,
                runs_ios: false,
            },
            |d| stands(d, within),
        );
        let mut steps = vec![
            Step::new(XCODE, "Xcode", developer.is_some(), Load::Unsized),
            Step::new(TERMS, "Xcode's license", accepted, Load::None),
            Step::new(SYSTEM, "iOS", runs_ios, Load::Unsized),
        ];
        match steps.as_mut_slice() {
            [xcode, _, _] if developer.is_none() => xcode_wanted(xcode),
            [_, terms, _] if !accepted => terms_wanted(terms),
            _ => {}
        }
        Setup {
            os: Os::Ios,
            licenses: LICENSES,
            steps,
        }
    }

    /// Has the licence of the Xcode in `developer` accepted: by the system's dialog when the person
    /// said they accept it, else by whatever they do about it elsewhere, Xcode's own window say.
    fn terms(&self, developer: &Path, accept: bool) -> Result<(), Failure> {
        let accepted = || stands(developer, ASK).accepted.then_some(());
        if accept {
            self.xcode.accept(developer)?;
            return accepted().ok_or_else(|| {
                Failure::new(Code::Engine, "Xcode did not finish its first launch")
            });
        }
        until(|| self.traces.clone(), accepted)
    }
}

impl Needs for Ios {
    fn look(&self, _: &Twins, within: Duration) -> Setup {
        self.state(within)
    }

    fn bring(
        &self,
        twins: &mut Twins,
        asked: &Asked<'_>,
        progress: &Progress<'_>,
    ) -> Result<(), Failure> {
        progress.step(XCODE, || {
            if self.xcode.chosen.is_some() {
                // Whatever comes, twin takes the one the person named.
                return self.xcode.developer().map(drop);
            }
            progress.change(XCODE, xcode_wanted);
            let there = || self.xcode.developer().ok();
            until(|| self.xcode.appears_in(), there).map(drop)
        })?;
        let developer = self.xcode.developer()?;
        progress.step(TERMS, || {
            progress.change(TERMS, terms_wanted);
            self.terms(&developer, asked.accept)
        })?;
        progress.step(SYSTEM, || {
            if stands(&developer, ASK).runs_ios {
                return Ok(());
            }
            room(twins.store.home(), IOS)?;
            bring_ios(&developer, |received, size| {
                progress.go_on(SYSTEM, |s| s.load = Load::Bytes { received, size });
            })?;
            if stands(&developer, ASK).runs_ios {
                return Ok(());
            }
            Err(Failure::new(
                Code::Engine,
                "Xcode brought iOS and makes no iPhone of it",
            ))
        })
    }
}

#[cfg(test)]
#[cfg(target_os = "macos")]
#[path = "setup_ios_tests.rs"]
mod tests;
