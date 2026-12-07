//! FAT names: what a long name may be, its 8.3 alias, and the entries that carry it.

use super::{ShortName, checksum, long_entries, valid};
use crate::code::Code;
use std::collections::BTreeSet;

fn short(name: &str, taken: &[&str]) -> String {
    let taken: BTreeSet<[u8; 11]> = taken
        .iter()
        .map(|t| ShortName::for_name(t, &BTreeSet::new()).0)
        .collect();
    String::from_utf8_lossy(&ShortName::for_name(name, &taken).0).into_owned()
}

#[test]
fn an_upper_case_8_3_name_is_its_own_short_name_and_needs_no_long_entries() {
    assert_eq!(ShortName::exact("EFI").map(|s| s.0), Some(*b"EFI        "));
    assert_eq!(
        ShortName::exact("$OEM$").map(|s| s.0),
        Some(*b"$OEM$      ")
    );
    assert_eq!(
        ShortName::exact("SETUP.EXE").map(|s| s.0),
        Some(*b"SETUP   EXE")
    );
    for not in [
        "efi",
        "Setup.exe",
        "LONGNAME9.EXE",
        "A.TOOL",
        "A.B.C",
        "WITH SPACE",
        ".X",
        "X.",
    ] {
        assert_eq!(ShortName::exact(not), None, "{not}");
    }
}

#[test]
fn another_name_gets_an_alias_with_a_numeric_tail_unique_in_its_folder() {
    assert_eq!(short("bootaa64.efi", &[]), "BOOTAA~1EFI");
    assert_eq!(short("$WinPEDriver$", &[]), "$WINPE~1   ");
    assert_eq!(short("Program Files", &[]), "PROGRA~1   ");
    assert_eq!(short("install2.swm", &["install.swm"]), "INSTAL~2SWM");
    assert_eq!(short("autounattend.xml", &[]), "AUTOUN~1XML");
    assert_eq!(short("é", &[]), "_~1        ");
}

#[test]
fn a_name_fat_cannot_hold_is_engine() {
    for bad in [
        "",
        ".",
        "..",
        "a/b",
        "a\\b",
        "a:b",
        "a*b",
        "a?b",
        "a\"b",
        "a<b",
        "a>b",
        "a|b",
        "tab\t",
        "dot.",
        "space ",
        &"x".repeat(256),
    ] {
        assert_eq!(valid(bad).map_err(|e| e.code), Err(Code::Engine), "{bad:?}");
    }
    for good in [
        "$OEM$",
        "Program Files",
        "install.swm",
        "é",
        &"x".repeat(255),
    ] {
        assert!(valid(good).is_ok(), "{good}");
    }
}

#[test]
fn long_entries_carry_the_name_in_utf16_last_part_first() {
    let s = ShortName::for_name("bootaa64.efi", &BTreeSet::new());
    let entries = long_entries("bootaa64.efi", &s);
    assert_eq!(entries.len(), 1);
    let e = entries[0];
    assert_eq!(e[0], 0x41, "the last (and only) part, number 1");
    assert_eq!(e[11], 0x0F);
    assert_eq!(e[13], checksum(&s));
    assert_eq!(&e[1..11], b"b\0o\0o\0t\0a\0");
    assert_eq!(
        &e[28..32],
        b"i\0\0\0",
        "the twelfth unit, then a NUL after the name"
    );
    let s9 = ShortName::for_name("setup.exe", &BTreeSet::new());
    let e9 = long_entries("setup.exe", &s9)[0];
    assert_eq!(
        &e9[22..26],
        b"\0\0\xff\xff",
        "a NUL after the name, then 0xFFFF"
    );
    assert_eq!(&e9[28..32], b"\xff\xff\xff\xff");
    let two = long_entries(
        "autounattend.xml",
        &ShortName::for_name("autounattend.xml", &BTreeSet::new()),
    );
    assert_eq!((two.len(), two[0][0], two[1][0]), (2, 0x42, 0x01));
}

#[test]
fn the_checksum_rotates_and_adds_every_byte() {
    let mut expected: u8 = 0;
    for b in *b"BOOTAA~1EFI" {
        expected = expected.rotate_right(1).wrapping_add(b);
    }
    assert_eq!(checksum(&ShortName(*b"BOOTAA~1EFI")), expected);
}
