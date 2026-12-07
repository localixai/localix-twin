//! The install medium made (docs/CONTRACT.md T59): the core's `win_media` plan run step by step
//! with `wimlib-imagex` into a work folder (the tree, `sources/boot.wim`, the one edition's install
//! image, the answer file, the drivers from the virtio-win disc, the agent), every part checked to
//! fit FAT32, then the core's FAT32 plan of that tree written as one disk (`fat_disk`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use twin_core::code::{Code, Failure};
use twin_core::fat32::{Entry, layout};
use twin_core::unattend::{Answers, answer_file};
use twin_core::win_media::{LABEL, Source, Step, fits_fat32, plan};
use twin_core::win_request::Edition;

/// What the medium is made of.
pub struct Inputs<'a> {
    /// `wimlib-imagex`.
    pub wimlib: &'a Path,
    /// The ESD, or the person's ISO.
    pub source: (&'a Path, Source),
    /// The edition installed.
    pub edition: Edition,
    /// The answer file's request.
    pub answers: &'a Answers,
    /// The virtio-win disc.
    pub virtio: &'a Path,
    /// The agent for Windows.
    pub agent: &'a Path,
}

fn engine(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Engine, format!("{what}: {e}"))
}

/// Runs `program` with `args`; its standard output.
fn run(program: &Path, args: &[&std::ffi::OsStr]) -> Result<Vec<u8>, Failure> {
    let out = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| engine(&format!("cannot run {}", program.display()), e))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(engine(
            &format!("{} failed", program.display()),
            String::from_utf8_lossy(&out.stderr).trim(),
        ))
    }
}

/// A disc image attached read-only at a folder while this lives.
struct Attached(PathBuf);

impl Attached {
    fn new(image: &Path, at: &Path) -> Result<Self, Failure> {
        fs::create_dir_all(at).map_err(|e| engine("cannot make a mount point", e))?;
        let hdiutil = Path::new("/usr/bin/hdiutil");
        let args = [
            "attach",
            "-readonly",
            "-nobrowse",
            "-noautoopen",
            "-mountpoint",
        ];
        let mut all: Vec<&std::ffi::OsStr> = args.iter().map(std::ffi::OsStr::new).collect();
        all.extend([at.as_os_str(), image.as_os_str()]);
        run(hdiutil, &all)?;
        Ok(Self(at.to_path_buf()))
    }
}

impl Drop for Attached {
    fn drop(&mut self) {
        let _ = Command::new("/usr/bin/hdiutil")
            .args(["detach", "-force"])
            .arg(&self.0)
            .output();
    }
}

/// `wimlib-imagex info --xml` prints the WIM's own XML, UTF-16 with its byte-order mark.
fn wim_xml(wimlib: &Path, wim: &Path) -> Result<String, Failure> {
    let raw = run(
        wimlib,
        &["info".as_ref(), wim.as_os_str(), "--xml".as_ref()],
    )?;
    Ok(match raw.strip_prefix(&[0xFF, 0xFE]) {
        Some(le) => {
            let (pairs, _) = le.as_chunks::<2>();
            let units: Vec<u16> = pairs.iter().map(|c| u16::from_le_bytes(*c)).collect();
            String::from_utf16_lossy(&units)
        }
        None => String::from_utf8_lossy(&raw).into_owned(),
    })
}

/// Copies the folder `from` into `to`, all but the file `except` (relative to `from`).
fn copy_tree(from: &Path, to: &Path, except: Option<&Path>) -> Result<(), Failure> {
    fs::create_dir_all(to).map_err(|e| engine("cannot make a folder", e))?;
    for e in fs::read_dir(from).map_err(|e| engine("cannot read a folder", e))? {
        let e = e.map_err(|e| engine("cannot read a folder", e))?;
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if except.is_some_and(|x| src == from.join(x)) {
            continue;
        }
        if src.is_dir() {
            copy_tree(
                &src,
                &dst,
                except.and_then(|x| x.strip_prefix(e.file_name()).ok()),
            )?;
        } else {
            fs::copy(&src, &dst).map_err(|e| engine("cannot copy", e))?;
        }
    }
    Ok(())
}

/// Makes the medium at `medium` from `i`, working in `work`, which it leaves empty.
///
/// # Errors
/// `usage` for an edition the image lacks; `engine` for a program's failure, a part FAT32
/// cannot hold, or a file that cannot be written.
pub fn make(i: &Inputs<'_>, work: &Path, medium: &Path, say: &dyn Fn(&str)) -> Result<(), Failure> {
    let _ = fs::remove_dir_all(work);
    let tree = work.join("tree");
    fs::create_dir_all(tree.join("sources")).map_err(|e| engine("cannot make the tree", e))?;
    let (source, kind) = i.source;
    let iso = match kind {
        Source::Iso => Some(Attached::new(source, &work.join("iso"))?),
        Source::Esd => None,
    };
    let install = iso
        .as_ref()
        .map_or_else(|| source.to_path_buf(), |m| m.0.join("sources/install.wim"));
    let size = fs::metadata(&install)
        .map_err(|e| engine("the install image", e))?
        .len();
    let steps = plan(&kind, &wim_xml(i.wimlib, &install)?, i.edition, size)?;
    let virtio = Attached::new(i.virtio, &work.join("virtio"))?;
    let clone = work.join("install.wim");
    for step in &steps {
        say(&format!("medium: {step:?}"));
        perform(i, step, (&tree, &clone, source), (iso.as_ref(), &virtio))?;
    }
    drop(virtio);
    drop(iso);
    let (entries, files) = listing(&tree)?;
    say("medium: writing the FAT32 disk");
    crate::fat_disk::write(&layout(&entries, LABEL)?, &files, medium)?;
    let _ = fs::remove_dir_all(work);
    Ok(())
}

fn perform(
    i: &Inputs<'_>,
    step: &Step,
    (tree, clone, source): (&Path, &Path, &Path),
    (iso, virtio): (Option<&Attached>, &Attached),
) -> Result<(), Failure> {
    let w = |args: &[&std::ffi::OsStr]| run(i.wimlib, args).map(drop);
    let n = |v: u32| v.to_string();
    match step {
        Step::ApplyTree { index } => w(&[
            "apply".as_ref(),
            source.as_os_str(),
            n(*index).as_ref(),
            tree.as_os_str(),
        ]),
        Step::ExtractIso { except } => match iso {
            Some(m) => copy_tree(&m.0, tree, Some(Path::new(except))),
            None => Err(engine("the medium", "no ISO to copy from")),
        },
        Step::ExportBoot { index, boot } => {
            let to = tree.join("sources/boot.wim");
            let mut a: Vec<&std::ffi::OsStr> = vec!["export".as_ref(), source.as_os_str()];
            let idx = n(*index);
            a.extend([idx.as_ref(), to.as_os_str(), "--compress=none".as_ref()]);
            if *boot {
                a.push("--boot".as_ref());
            }
            w(&a)
        }
        Step::CloneInstall => {
            let from =
                iso.map_or_else(|| source.to_path_buf(), |m| m.0.join("sources/install.wim"));
            fs::copy(from, clone)
                .map(drop)
                .map_err(|e| engine("cannot clone the install image", e))
        }
        Step::DeleteImage { index } => w(&[
            "delete".as_ref(),
            clone.as_os_str(),
            n(*index).as_ref(),
            "--soft".as_ref(),
        ]),
        Step::KeepInstall { to } => {
            fs::rename(clone, tree.join(to)).map_err(|e| engine("cannot move the install image", e))
        }
        Step::SplitInstall { to, part_mib } => {
            let first = tree.join(to);
            w(&[
                "split".as_ref(),
                clone.as_os_str(),
                first.as_os_str(),
                n_u64(*part_mib).as_ref(),
            ])?;
            fs::remove_file(clone).map_err(|e| engine("cannot remove the clone", e))
        }
        Step::AnswerFile { to } => fs::write(tree.join(to), answer_file(i.answers))
            .map_err(|e| engine("cannot write the answer file", e)),
        Step::Driver { from, to } => copy_tree(&virtio.0.join(from), &tree.join(to), None),
        Step::Agent { to } => {
            let dst = tree.join(to);
            if let Some(dir) = dst.parent() {
                fs::create_dir_all(dir).map_err(|e| engine("cannot make the agent's folder", e))?;
            }
            fs::copy(i.agent, dst)
                .map(drop)
                .map_err(|e| engine("cannot copy the agent", e))
        }
    }
}

fn n_u64(v: u64) -> String {
    v.to_string()
}

/// Every folder and file of `tree`, relative and `/`-separated, sorted, with each file's host path;
/// a file FAT32 cannot hold is a failure.
fn listing(tree: &Path) -> Result<(Vec<Entry>, Vec<Option<PathBuf>>), Failure> {
    let mut found: Vec<(String, Option<(u64, PathBuf)>)> = Vec::new();
    let mut stack = vec![tree.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in fs::read_dir(&dir).map_err(|e| engine("cannot read the tree", e))? {
            let p = e.map_err(|e| engine("cannot read the tree", e))?.path();
            let rel = p.strip_prefix(tree).map_err(|e| engine("the tree", e))?;
            let rel = rel.to_string_lossy().into_owned();
            if p.is_dir() {
                stack.push(p);
                found.push((rel, None));
            } else {
                let size = fs::metadata(&p).map_err(|e| engine("the tree", e))?.len();
                if !fits_fat32(size) {
                    return Err(engine(
                        "the medium",
                        format!("{rel} is too large for FAT32"),
                    ));
                }
                found.push((rel, Some((size, p))));
            }
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(found
        .into_iter()
        .map(|(path, f)| {
            let size = f.as_ref().map(|(s, _)| *s);
            (Entry { path, size }, f.map(|(_, p)| p))
        })
        .unzip())
}
