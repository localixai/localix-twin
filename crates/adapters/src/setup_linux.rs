//! What a Linux twin needs (docs/CONTRACT.md T54, T69): Ubuntu's cloud image in the cache, and the
//! ready image made from it, the one `twin create --os linux` makes by itself.

use crate::download::Pinned;
use crate::setup::{Asked, Needs, Progress, room};
use crate::twins::Twins;
use crate::twins_choose::LINUX_IMAGE;
use crate::twins_linux::{CLOUD, cached, cloud_image};
use crate::vm_store::VM_JSON;
use std::time::Duration;
use twin_core::code::Failure;
use twin_core::record::Os;
use twin_core::setup::{Load, Setup, Step};

/// The steps' names for programs.
const SYSTEM: &str = "system";
const PREPARE: &str = "prepare";

/// What a ready image takes on the disk, its bare one beside it while it is made.
const IMAGE: u64 = 4_000_000_000;

/// What making the image says, by how its line begins, and the same for somebody who only waits. A
/// line that is not here changes nothing of what they read.
const WORDS: &[(&str, &str)] = &[
    ("image ", "another command makes it: waiting"),
    ("writing the disk", "making its disk"),
    ("first boot", "starting it for the first time"),
    ("the desktop", "installing its desktop"),
    ("the golden settings", "setting it up"),
    ("one more start", "starting it once more"),
    ("keeping it", "keeping it"),
];

pub(crate) struct Linux;

impl Needs for Linux {
    fn look(&self, twins: &Twins, _: Duration) -> Setup {
        let image = twins.default_image(Os::Linux).is_some();
        // An install that was cut goes on from its bare image, which needs no download any more.
        let bare = twins.store.images().join(format!("{LINUX_IMAGE}-bare"));
        let received = CLOUD.here(&cached(&twins.store.cache()));
        let Pinned { size, .. } = CLOUD;
        let system = image || bare.join(VM_JSON).is_file() || received == size;
        Setup {
            os: Os::Linux,
            licenses: &[],
            steps: vec![
                Step::new(
                    SYSTEM,
                    "Ubuntu 24.04",
                    system,
                    Load::Bytes { received, size },
                ),
                Step::new(PREPARE, "Its desktop", image, Load::None),
            ],
        }
    }

    fn bring(
        &self,
        twins: &mut Twins,
        asked: &Asked<'_>,
        progress: &Progress<'_>,
    ) -> Result<(), Failure> {
        progress.step(SYSTEM, || {
            room(twins.store.home(), CLOUD.size.saturating_add(IMAGE))?;
            cloud_image(&twins.store.cache(), &|_| {}, &mut |have, _| {
                progress.go_on(SYSTEM, |s| {
                    let size = CLOUD.size;
                    s.load = Load::Bytes {
                        received: have,
                        size,
                    };
                    s.said = (have == size).then(|| "checking it".to_owned());
                });
            })
            .map(drop)
        })?;
        progress.step(PREPARE, || {
            let words = |line: &str| {
                if let Some((_, said)) = WORDS.iter().find(|(begins, _)| line.starts_with(begins)) {
                    progress.said(PREPARE, said);
                }
            };
            room(twins.store.home(), IMAGE)?;
            twins.image_for(Os::Linux, asked.linux, &words).map(drop)
        })
    }
}
