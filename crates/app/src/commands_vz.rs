//! The commands of `vz` twins and images (docs/CONTRACT.md T12): `create`, `up`, `down`, `run`
//! (the runner, which `up` starts), and `image install|make|list|rm`.

use crate::cli::Args;
use crate::commands::{Done, out};
use crate::commands_image;
use crate::commands_record::with_recording;
use serde_json::json;
use std::io::Write;
use std::path::PathBuf;
use twin_adapters::engine::{Down, Up};
use twin_adapters::twins::Twins;
use twin_adapters::twins_install::Install;
use twin_adapters::twins_linux::LinuxInstall;
use twin_adapters::vz_runner::Options;
use twin_core::bundle::{DisplaySize, Size};
use twin_core::code::{Code, Failure};
use twin_core::record::Os;

fn shares(a: &Args) -> Vec<String> {
    a.value("--share")
        .map(|s| {
            s.split(',')
                .filter(|x| !x.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// `twin run`: the runner. It answers once, on stdout, when the machine runs (`up` waits for that
/// line), and again when it stops.
///
/// # Errors
/// The runner's failure.
pub(crate) fn run_machine(home: PathBuf, a: &Args) -> Result<Done, Failure> {
    let name = a.at(0).to_owned();
    let opts = Options {
        fresh: a.has("--fresh"),
        shares: shares(a),
        guest_linux: guest_linux(),
        view_by_screen: view_by_screen(),
    };
    let json = a.json;
    let who = name.clone();
    Twins::run_any(home, &name, opts, move |rec| {
        let line = if json {
            json!({ "ready": { "screen": rec.screen, "agent": rec.agent, "pid": rec.pid } })
                .to_string()
        } else {
            format!("{who} runs: screen {}, agent {}", rec.screen, rec.agent)
        };
        let mut o = std::io::stdout();
        // The one who started the runner may be gone: a closed stdout is no failure.
        let _ = writeln!(o, "{line}").and_then(|()| o.flush());
        Ok(())
    })?;
    out(json!({ "stopped": name }), format!("{name} stopped"))
}

/// `twin image install`: macOS from Apple's restore image, made into the one ready image (T12,
/// T43) unless `--bare`. Progress goes to stderr, a line at a time; the answer to stdout.
///
/// # Errors
/// A bad number, or the install's or the prepare's failure.
pub(crate) fn install_image(home: PathBuf, a: &Args) -> Result<Done, Failure> {
    let name = a.at(0).to_owned();
    let bare = a.has("--bare");
    let os = a.value("--os").map(Os::parse).transpose()?;
    match os {
        Some(Os::Linux) => return install_linux(home, a, &name, bare),
        Some(Os::Android) => {
            return Err(Failure::new(
                Code::Unsupported,
                "Android twins are made from Android Virtual Devices: `twin create <name> --os android [--from <device>]`",
            ));
        }
        Some(Os::Ios) => {
            return Err(Failure::new(
                Code::Unsupported,
                "iOS twins are iOS Simulator devices: `twin create <name> --os ios [--from <device type>]`",
            ));
        }
        Some(Os::Macos) | None => {}
    }
    let how = Install {
        ipsw: a.value("--ipsw").map(PathBuf::from),
        disk_gib: disk(a)?,
        size: size(a)?,
        keep_ipsw: a.has("--keep-ipsw"),
    };
    let ready = commands_image::prepare_how(a)?;
    let ready = (!bare).then_some(&ready);
    let (b, took) = Twins::image_install_from_main(home, &name, how, ready, |line| {
        let _ = writeln!(std::io::stderr(), "{line}");
    })?;
    if bare {
        return out(
            json!({ "image": name, "cpus": b.cpus, "memoryMiB": b.memory_mib, "bare": true }),
            format!(
                "bare image {name} installed: {} cpus, {} MiB",
                b.cpus, b.memory_mib
            ),
        );
    }
    out(
        json!({ "image": name, "ms": took.as_millis() }),
        format!("image {name} installed and made ready"),
    )
}

/// The Linux guest's agent named by `$TWIN_GUEST_LINUX`, if any (T54).
pub(crate) fn guest_linux() -> Option<String> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the app is where the environment is read (LS-CORE-3)"
    )]
    std::env::var("TWIN_GUEST_LINUX")
        .ok()
        .filter(|v| !v.is_empty())
}

/// Whether `$TWIN_VIEW` is `screen`: a live view takes a machine's pictures from its VNC screen even
/// where the framework hands them over (T68), as on a macOS that does not.
fn view_by_screen() -> bool {
    #[expect(
        clippy::disallowed_methods,
        reason = "the app is where the environment is read (LS-CORE-3)"
    )]
    std::env::var("TWIN_VIEW").is_ok_and(|v| v == "screen")
}

/// `twin image install <name> --os linux` (T54): Ubuntu's cloud image made into the ready Linux
/// image unless `--bare`; progress on stderr.
fn install_linux(home: PathBuf, a: &Args, name: &str, bare: bool) -> Result<Done, Failure> {
    let how = LinuxInstall {
        disk_gib: disk(a)?,
        size: size(a)?,
        agent: guest_linux(),
    };
    let timeout = std::time::Duration::from_millis(
        a.value("--timeout")
            .map_or(Ok(1_800_000), |t| crate::commands::num("--timeout", t))?,
    );
    let start = twin_adapters::clock::now();
    let mut twins = Twins::new(home);
    twins.image_install_linux(name, &how, (bare, timeout), &|line| {
        let _ = writeln!(std::io::stderr(), "prepare: {line}");
    })?;
    let ms = start.elapsed().as_millis();
    out(
        json!({ "image": name, "os": "linux", "bare": bare, "ms": ms }),
        format!("image {name} (linux) installed in {} s", ms / 1000),
    )
}

/// Runs one of the commands.
///
/// # Errors
/// The command's failure.
pub(crate) fn run(twins: &mut Twins, a: &Args) -> Result<Done, Failure> {
    let name = a.at(0);
    match a.command.as_slice() {
        ["create"] => {
            let os = a.value("--os").map(Os::parse).transpose()?;
            let linux = LinuxInstall::standard(guest_linux());
            let (r, from) =
                twins.create_for(name, (a.value("--from"), os), size(a)?, &linux, &|l| {
                    let _ = writeln!(std::io::stderr(), "{l}");
                })?;
            out(
                json!({ "created": r.name.as_str(), "os": r.os.as_str(), "from": from }),
                format!("created {name} ({}) from {from}", r.os.as_str()),
            )
        }
        ["up"] => {
            let how = Up {
                fresh: a.has("--fresh"),
                shares: shares(a),
            };
            // From the command's start: an Android or iPhone runner boots its device before
            // `up` returns, so the time after it alone would read as nothing.
            let started = twin_adapters::clock::now();
            twins.up(name, &how)?;
            // `--wait`: until the agent answers, so the next command needs no loop of its own.
            let ready = if a.has("--wait") {
                let ms = a
                    .value("--timeout")
                    .map_or(Ok(180_000), |t| crate::commands::num::<u64>("--timeout", t))?;
                twins.wait_ready(name, std::time::Duration::from_millis(ms))?;
                Some(started.elapsed())
            } else {
                None
            };
            let (r, s) = twins.show(name)?;
            let mut v = crate::commands::described(&r, s);
            if let (Some(d), serde_json::Value::Object(m)) = (ready, &mut v) {
                m.insert("readyMs".into(), json!(d.as_millis()));
            }
            let human = ready.map_or_else(
                || format!("{name} is up: {}", r.screen.as_str()),
                |d| format!("{name} is up and ready in {:.1} s", d.as_secs_f64()),
            );
            out(v, human)
        }
        ["down"] => {
            let how = if a.has("--force") {
                Down::Kill
            } else if a.has("--suspend") {
                Down::Suspend
            } else {
                Down::Stop
            };
            let recorded = twins.down(name, how)?;
            let answer = json!({ "down": name });
            let (v, line) = with_recording(answer, format!("{name} is down"), recorded);
            out(v, line)
        }
        ["image", "make"] => {
            let from = a
                .value("--from")
                .ok_or_else(|| Failure::usage("image make needs --from"))?;
            twins.image_make(name, from, size(a)?, &mut |l| {
                let _ = writeln!(std::io::stderr(), "{l}");
            })?;
            out(
                json!({ "image": name }),
                format!("image {name} made from {from}"),
            )
        }
        ["image", "prepare"] => commands_image::prepare(twins, a),
        ["image", "warm"] => commands_image::warm(twins, a),
        ["image", "list"] => {
            let list = twins.images();
            let text = list
                .iter()
                .map(|(n, b)| {
                    let d = b.display;
                    format!(
                        "{n}  {}, {} cpus, {} MiB, display {}x{} at {} ppi",
                        b.os().as_str(),
                        b.cpus,
                        b.memory_mib,
                        d.width,
                        d.height,
                        d.ppi
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            out(images_json(twins), text)
        }
        ["image", "rm"] => {
            twins.image_remove(name)?;
            out(json!({ "removed": name }), format!("removed image {name}"))
        }
        other => Err(Failure::usage(format!("no command {}", other.join(" ")))),
    }
}

/// `--disk` (GiB), where given.
fn disk(a: &Args) -> Result<Option<u64>, Failure> {
    a.value("--disk")
        .map(|t| crate::commands::num("--disk", t))
        .transpose()
}

/// `--cpus`, `--memory` (MiB) and `--display`, where given.
fn size(a: &Args) -> Result<Size, Failure> {
    let cpus = a
        .value("--cpus")
        .map(|t| crate::commands::num::<u64>("--cpus", t))
        .transpose()?
        .map(|c| u32::try_from(c).map_err(|e| Failure::usage(format!("--cpus: {e}"))))
        .transpose()?;
    let memory_mib = a
        .value("--memory")
        .map(|t| crate::commands::num::<u64>("--memory", t))
        .transpose()?;
    Ok(Size {
        cpus,
        memory_mib,
        display: display(a)?,
    })
}

/// `--display <width>x<height>[@ppi]`, where given.
pub(crate) fn display(a: &Args) -> Result<Option<DisplaySize>, Failure> {
    a.value("--display").map(DisplaySize::parse).transpose()
}

/// The images as `image list` and the `twin_images` tool give them.
pub(crate) fn images_json(twins: &Twins) -> serde_json::Value {
    let v: Vec<_> = twins
        .images()
        .iter()
        .map(|(n, b)| json!({ "name": n, "os": b.os().as_str(), "cpus": b.cpus, "memoryMiB": b.memory_mib, "display": b.display }))
        .collect();
    json!(v)
}
