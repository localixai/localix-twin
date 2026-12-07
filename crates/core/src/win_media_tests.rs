//! The plan of the install medium, from a WIM's description as `wimlib-imagex info --xml` gives it.

use super::{FAT32_MAX_FILE, Source, Step, fits_fat32, images, plan};
use crate::code::Code;
use crate::win_request::Edition;
use std::fmt::Write as _;

/// A WIM description of `editions` after the three setup images of an ESD.
fn esd_info(editions: &[&str]) -> String {
    let setup = [
        "Windows Setup Media",
        "Microsoft Windows PE (ARM64)",
        "Microsoft Windows Setup (ARM64)",
    ];
    let mut images = String::new();
    for (i, name) in setup.iter().enumerate() {
        write!(
            images,
            "<IMAGE INDEX=\"{}\"><NAME>{name}</NAME></IMAGE>",
            i + 1
        )
        .unwrap();
    }
    for (i, id) in editions.iter().enumerate() {
        write!(
            images,
            "<IMAGE INDEX=\"{}\"><NAME>Windows 11 {id}</NAME><WINDOWS><EDITIONID>{id}</EDITIONID></WINDOWS></IMAGE>",
            i + 4
        )
        .unwrap();
    }
    format!("<WIM><TOTALBYTES>1</TOTALBYTES>{images}</WIM>")
}

const GIB: u64 = 1024 * 1024 * 1024;

#[test]
fn images_are_read_with_their_index_and_edition() {
    let read = images(&esd_info(&["Core", "Professional"])).unwrap();
    let ids: Vec<(u32, &str)> = read
        .iter()
        .map(|i| (i.index, i.edition_id.as_str()))
        .collect();
    assert_eq!(
        ids,
        [(1, ""), (2, ""), (3, ""), (4, "Core"), (5, "Professional")]
    );
}

#[test]
fn an_esd_becomes_the_tree_the_boot_wim_and_the_one_edition_split() {
    let p = plan(
        &Source::Esd,
        &esd_info(&["Core", "CoreN", "Professional", "Education"]),
        Edition::Pro,
        4_538_168_553,
    )
    .unwrap();
    let head: Vec<Step> = p.iter().take(9).cloned().collect();
    assert_eq!(
        head,
        [
            Step::ApplyTree { index: 1 },
            Step::ExportBoot {
                index: 2,
                boot: false
            },
            Step::ExportBoot {
                index: 3,
                boot: true
            },
            Step::CloneInstall,
            Step::DeleteImage { index: 7 },
            Step::DeleteImage { index: 5 },
            Step::DeleteImage { index: 4 },
            Step::DeleteImage { index: 3 },
            Step::DeleteImage { index: 2 },
        ]
    );
    assert!(p.contains(&Step::DeleteImage { index: 1 }));
    assert!(
        !p.contains(&Step::DeleteImage { index: 6 }),
        "the edition stays, as index 1"
    );
    assert!(p.contains(&Step::SplitInstall {
        to: "sources/install.swm".into(),
        part_mib: 3800
    }));
    assert!(p.contains(&Step::AnswerFile {
        to: "Autounattend.xml".into()
    }));
    assert!(p.contains(&Step::Agent {
        to: "sources/$OEM$/$1/Program Files/localix-twin/twin.exe".into()
    }));
}

#[test]
fn an_install_under_4_gib_is_kept_whole() {
    let p = plan(
        &Source::Esd,
        &esd_info(&["Professional"]),
        Edition::Pro,
        3 * GIB,
    )
    .unwrap();
    assert!(p.contains(&Step::KeepInstall {
        to: "sources/install.esd".into()
    }));
    assert!(!p.iter().any(|s| matches!(s, Step::SplitInstall { .. })));
}

#[test]
fn an_iso_keeps_its_tree_and_boot_wim_and_plans_its_install_wim_the_same_way() {
    let info = "<WIM><IMAGE INDEX=\"1\"><WINDOWS><EDITIONID>Core</EDITIONID></WINDOWS></IMAGE>\
                <IMAGE INDEX=\"2\"><WINDOWS><EDITIONID>Professional</EDITIONID></WINDOWS></IMAGE></WIM>";
    let p = plan(&Source::Iso, info, Edition::Home, 7 * GIB).unwrap();
    assert_eq!(
        p.first(),
        Some(&Step::ExtractIso {
            except: "sources/install.wim".into()
        })
    );
    assert!(
        !p.iter()
            .any(|s| matches!(s, Step::ExportBoot { .. } | Step::ApplyTree { .. }))
    );
    assert!(
        p.contains(&Step::DeleteImage { index: 2 }) && !p.contains(&Step::DeleteImage { index: 1 })
    );
    assert!(p.contains(&Step::SplitInstall {
        to: "sources/install.swm".into(),
        part_mib: 3800
    }));
}

#[test]
fn drivers_go_to_setup_and_to_the_installed_windows() {
    let p = plan(
        &Source::Esd,
        &esd_info(&["Professional"]),
        Edition::Pro,
        GIB,
    )
    .unwrap();
    let copies: Vec<(String, String)> = p
        .iter()
        .filter_map(|s| {
            if let Step::Driver { from, to } = s {
                Some((from.clone(), to.clone()))
            } else {
                None
            }
        })
        .collect();
    assert!(copies.contains(&("viostor/w11/ARM64".into(), "$WinPEDriver$/viostor".into())));
    assert!(copies.contains(&("NetKVM/w11/ARM64".into(), "$WinPEDriver$/NetKVM".into())));
    assert!(
        !copies.iter().any(|(_, to)| to == "$WinPEDriver$/viogpudo"),
        "no display driver in Setup"
    );
    for name in ["NetKVM", "viostor", "vioserial", "Balloon", "viogpudo"] {
        assert!(
            copies
                .iter()
                .any(|(_, to)| *to == format!("sources/$OEM$/$$/Drivers/{name}")),
            "{name}"
        );
    }
}

#[test]
fn an_edition_the_image_lacks_is_usage_naming_those_it_has() {
    let e = plan(
        &Source::Esd,
        &esd_info(&["Core", "Professional"]),
        Edition::Education,
        GIB,
    )
    .unwrap_err();
    assert_eq!(e.code, Code::Usage);
    assert!(e.message.contains("home, pro"), "{e}");
}

#[test]
fn an_esd_without_its_setup_images_or_a_description_that_is_no_wim_is_engine() {
    let short = "<WIM><IMAGE INDEX=\"1\"><WINDOWS><EDITIONID>Professional</EDITIONID></WINDOWS></IMAGE></WIM>";
    assert_eq!(
        plan(&Source::Esd, short, Edition::Pro, GIB).map_err(|e| e.code),
        Err(Code::Engine)
    );
    for bad in ["", "<WIM>", "<WIM><IMAGE INDEX=\"x\"/></WIM>", "<NOTWIM/>"] {
        assert_eq!(images(bad).map_err(|e| e.code), Err(Code::Engine), "{bad}");
    }
}

#[test]
fn fat32_holds_files_under_4_gib() {
    assert!(fits_fat32(FAT32_MAX_FILE));
    assert!(!fits_fat32(FAT32_MAX_FILE + 1));
    assert_eq!(FAT32_MAX_FILE, 4 * GIB - 1);
}
