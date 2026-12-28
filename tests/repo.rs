//! The rules of AGENTS.md that a test can hold, over every crate of the workspace. Each failure
//! names the file and the rule to fix, never this test (LS-GATE-7).

use std::path::{Path, PathBuf};

/// LS-REPO-1: the most lines of working code (not blank, not a comment) a file may hold.
const MAX_FILE_LINES: usize = 300;

/// LS-ARCH-1, LS-ARCH-2: each crate of `crates/`, and the workspace crates it may name. A crate
/// missing from this table fails the test: a new crate takes its place here first.
const CRATES: &[(&str, &[&str])] = &[
    ("core", &[]),
    ("vz", &[]),
    ("adapters", &["twin-core", "twin-vz"]),
    ("app", &["twin-core", "twin-adapters"]),
];

/// LS-ARCH-2: what each module of the core may import; a module names only those below it.
#[rustfmt::skip]
const CORE_LAYERS: &[(&str, &[&str])] = &[
    ("lib", &[
        "access", "agent_wire", "android_packages", "bundle", "bundle_tart", "cadence", "camera", "camera_edit", "camera_path", "camera_shots", "camera_tape", "typed_area", "code", "details", "display", "doctor", "excerpt", "flicker", "frame", "geometry", "keys", "linux_image", "motion", "name", "pixels",
        "plan", "pointer", "prepare", "profile", "qcow2", "record", "render", "rfb_reader", "rfb_server", "rfb_update", "rfb_wire", "screen_diff", "setup", "shell", "proto", "emulator_wire", "sim_catalog", "sim_input", "steps", "video_wire",
        "style_linux", "style_macos", "styling", "units", "url", "view_android", "view_desktop", "view_flow", "view_ios", "view_keys", "view_touch", "view_wire",
    ]),
    ("code", &[]), ("units", &[]), ("excerpt", &[]), ("pixels", &[]),
    ("geometry", &["code"]),
    ("name", &["code"]),
    ("url", &["code"]),
    ("keys", &["code"]),
    ("pointer", &[]),
    ("motion", &["pointer"]),
    ("cadence", &["code", "keys", "motion"]),
    ("steps", &["code", "pointer"]),
    ("camera", &["code"]),
    ("camera_shots", &["camera"]),
    ("camera_path", &["camera", "camera_shots"]),
    ("typed_area", &["camera"]),
    ("camera_edit", &["camera", "typed_area"]),
    ("camera_tape", &["camera", "code"]),
    ("flicker", &[]),
    ("record", &["code", "name", "url"]),
    ("details", &["name", "record", "units", "url"]),
    ("access", &["code"]),
    ("display", &["code"]),
    ("agent_wire", &["code"]),
    ("video_wire", &["agent_wire", "code"]),
    ("shell", &["agent_wire", "code", "record"]),
    ("bundle", &["code", "record"]), ("bundle_tart", &["bundle", "code"]), ("qcow2", &["code"]), ("linux_image", &[]),
    ("frame", &["code", "pixels"]),
    ("desktop", &["frame"]), ("setup", &["record", "units"]), ("android_packages", &["setup"]), ("doctor", &["record"]),
    ("render", &["frame", "geometry", "pixels"]),
    ("rfb_wire", &["code", "pixels"]),
    ("rfb_reader", &["code", "rfb_wire"]),
    ("rfb_server", &["code", "pixels", "rfb_wire"]),
    ("rfb_update", &["pixels", "rfb_reader", "rfb_wire"]),
    ("screen_diff", &["pixels", "rfb_update"]),
    ("proto", &["code"]),
    ("emulator_wire", &["code", "proto"]),
    ("sim_catalog", &["code"]),
    ("sim_input", &[]),
    ("view_wire", &["code", "geometry"]), ("view_flow", &["view_wire"]), ("view_keys", &["keys"]), ("view_touch", &["view_wire"]),
    ("view_ios", &["code", "keys", "sim_input", "view_keys", "view_touch", "view_wire"]),
    ("view_android", &["code", "emulator_wire", "geometry", "view_touch", "view_wire"]),
    ("view_desktop", &["code", "geometry", "keys", "pointer", "view_keys", "view_touch", "view_wire"]),
    ("profile", &["code"]),
    ("plan", &["code", "profile", "record"]),
    ("style_macos", &["code", "plan", "profile", "record"]),
    ("prepare", &["access", "style_macos"]),
    ("style_linux", &["code", "plan", "profile", "record"]),
    ("styling", &["code", "plan", "profile", "record", "style_linux", "style_macos"]),
];

/// LS-CORE-1: what the core's sources never name, outside a comment.
const IO_WORDS: &[&str] = &[
    "std::fs",
    "std::net",
    "std::process",
    "std::env",
    "std::thread",
    "std::io",
    "Instant",
    "SystemTime",
    "println!",
    "eprintln!",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).expect("a readable file")
}

fn files(dir: &Path, extension: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for entry in entries {
            let p = entry.expect("an entry").path();
            if p.is_dir() && !p.ends_with("target") {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == extension) {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

fn sources() -> Vec<PathBuf> {
    let mut all = files(&root().join("crates"), "rs");
    all.extend(files(&root().join("tests"), "rs"));
    all
}

fn name(p: &Path) -> String {
    p.strip_prefix(root()).unwrap_or(p).display().to_string()
}

fn code(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("//"))
}

#[test]
fn ls_repo_1_files_are_small() {
    let over: Vec<String> = sources()
        .into_iter()
        .filter_map(|p| {
            let n = code(&read(&p)).count();
            (n > MAX_FILE_LINES).then(|| format!("{}: {n} lines", name(&p)))
        })
        .collect();
    assert!(
        over.is_empty(),
        "LS-REPO-1, over {MAX_FILE_LINES} lines: {over:#?}"
    );
}

#[test]
fn ls_doc_3_every_file_says_what_it_is() {
    let bare: Vec<String> = sources()
        .into_iter()
        .filter(|p| !read(p).starts_with("//!"))
        .map(|p| name(&p))
        .collect();
    assert!(
        bare.is_empty(),
        "LS-DOC-3, a file opens with `//!` saying what it is: {bare:#?}"
    );
}

#[test]
fn ls_doc_7_english_only() {
    let other: Vec<String> = sources()
        .into_iter()
        .filter(|p| {
            read(p)
                .chars()
                .any(|c| ('\u{400}'..='\u{4ff}').contains(&c))
        })
        .map(|p| name(&p))
        .collect();
    assert!(
        other.is_empty(),
        "LS-DOC-7, code and comments are in English: {other:#?}"
    );
}

#[test]
fn ls_core_1_the_core_does_no_io() {
    let mut found = Vec::new();
    for p in files(&root().join("crates/core/src"), "rs") {
        let text = read(&p);
        for word in IO_WORDS {
            if code(&text).any(|l| l.contains(word)) {
                found.push(format!("{}: {word}", name(&p)));
            }
        }
    }
    assert!(
        found.is_empty(),
        "LS-CORE-1, the core does no I/O: {found:#?}"
    );
}

/// The workspace crates a manifest's `[dependencies]` names.
fn workspace_deps(manifest: &str) -> Vec<String> {
    let mut inside = false;
    let mut deps = Vec::new();
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[dependencies]";
        } else if inside && line.starts_with("twin-") {
            let dep = line.split(['.', ' ', '=']).next().unwrap_or_default();
            deps.push(dep.to_owned());
        }
    }
    deps
}

#[test]
fn ls_arch_2_crates_name_only_those_below() {
    let mut wrong = Vec::new();
    for dir in std::fs::read_dir(root().join("crates")).expect("crates/") {
        let dir = dir.expect("an entry").path();
        let crate_name = dir
            .file_name()
            .expect("a name")
            .to_string_lossy()
            .into_owned();
        let Some((_, allowed)) = CRATES.iter().find(|(c, _)| *c == crate_name) else {
            wrong.push(format!("crates/{crate_name}: not in CRATES (LS-ARCH-1)"));
            continue;
        };
        for dep in workspace_deps(&read(&dir.join("Cargo.toml"))) {
            if !allowed.contains(&dep.as_str()) {
                wrong.push(format!("crates/{crate_name} names {dep}"));
            }
        }
    }
    assert!(wrong.is_empty(), "LS-ARCH-2: {wrong:#?}");
}

#[test]
fn ls_arch_2_core_modules_import_only_below() {
    let src = root().join("crates/core/src");
    let mut wrong = Vec::new();
    for p in files(&src, "rs") {
        let module = p
            .file_stem()
            .expect("a stem")
            .to_string_lossy()
            .trim_end_matches("_tests")
            .to_owned();
        let Some((_, allowed)) = CORE_LAYERS.iter().find(|(m, _)| *m == module) else {
            wrong.push(format!("{}: not in CORE_LAYERS (LS-ARCH-1)", name(&p)));
            continue;
        };
        for line in read(&p).lines() {
            let line = line.trim();
            let rest = line
                .strip_prefix("use crate::")
                .or_else(|| line.strip_prefix("mod "));
            let Some(rest) = rest else { continue };
            let used = rest.split([':', ';', '{', ' ']).next().unwrap_or_default();
            if used != "tests" && !allowed.contains(&used) {
                wrong.push(format!("{}: `{module}` uses `{used}`", name(&p)));
            }
        }
    }
    assert!(wrong.is_empty(), "LS-ARCH-2: {wrong:#?}");
}

#[test]
fn ls_rs_1_every_crate_takes_the_workspace_lints() {
    let mut manifests = files(&root().join("crates"), "toml");
    manifests.push(root().join("tests/Cargo.toml"));
    let loose: Vec<String> = manifests
        .into_iter()
        .filter(|p| p.ends_with("Cargo.toml") && !read(p).contains("[lints]\nworkspace = true"))
        .map(|p| name(&p))
        .collect();
    assert!(
        loose.is_empty(),
        "LS-RS-1, `[lints] workspace = true`: {loose:#?}"
    );
}

#[test]
fn ls_repo_3_unit_tests_sit_beside_their_file() {
    let loose: Vec<String> = sources()
        .into_iter()
        .filter(|p| p.to_string_lossy().ends_with("_tests.rs"))
        .filter(|p| {
            let file = p
                .file_name()
                .expect("a name")
                .to_string_lossy()
                .into_owned();
            let owner = p.with_file_name(file.replace("_tests.rs", ".rs"));
            !std::fs::read_to_string(owner)
                .is_ok_and(|t| t.contains(&format!("#[path = \"{file}\"]")))
        })
        .map(|p| name(&p))
        .collect();
    assert!(
        loose.is_empty(),
        "LS-REPO-3, x_tests.rs is wired from x.rs by #[path]: {loose:#?}"
    );
}

#[test]
fn ls_arch_6_no_grab_bag_modules() {
    let bad: Vec<String> = sources()
        .into_iter()
        .filter(|p| {
            p.iter().any(|part| {
                ["utils", "util", "common", "helpers", "misc"]
                    .iter()
                    .any(|w| part.to_string_lossy().trim_end_matches(".rs") == *w)
            })
        })
        .map(|p| name(&p))
        .collect();
    assert!(
        bad.is_empty(),
        "LS-ARCH-6, name a module for what it is: {bad:#?}"
    );
}

#[test]
fn ls_evid_8_no_test_switched_off_without_a_reason() {
    let off: Vec<String> = sources()
        .into_iter()
        .filter(|p| code(&read(p)).any(|l| l == "#[ignore]"))
        .map(|p| name(&p))
        .collect();
    assert!(
        off.is_empty(),
        "LS-EVID-8, `#[ignore = \"why\"]`, never a bare `#[ignore]`: {off:#?}"
    );
}
