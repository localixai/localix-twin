//! `twin bench` (docs/CONTRACT.md T37): the figures `bench/budgets.json` holds this build to,
//! each the median of several runs: a screenshot of a held 2048x1536 frame at the default size,
//! a click's round trip, applying a full Raw frame, and listing 50 twins.

use crate::bench_screen::{frame_update, start};
use crate::clock::{ms_f64, now};
use crate::png_file;
use crate::screen::Session;
use crate::twins::Twins;
use serde_json::{Value, json};
use std::time::Duration;
use twin_core::code::{Code, Failure};
use twin_core::frame::Frame;
use twin_core::geometry::{Shot, ShotSpec};
use twin_core::render::render;
use twin_core::rfb_reader::{Event, Reader};
use twin_core::rfb_wire::{self, Parse};
use twin_core::url::ScreenUrl;

const RUNS: usize = 9;
const W: u16 = 2048;
const H: u16 = 1536;

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(f64::NAN)
}

fn time(mut f: impl FnMut() -> Result<(), Failure>) -> Result<f64, Failure> {
    f()?;
    let mut runs = Vec::with_capacity(RUNS);
    for _ in 0..RUNS {
        let t = now();
        f()?;
        runs.push(ms_f64(t));
    }
    Ok(median(runs))
}

/// Measures every budget and returns `[{id, ms, about}]`.
///
/// # Errors
/// `engine` when a measurement cannot run.
pub fn run() -> Result<Value, Failure> {
    let screen = start(W, H)?;
    let session = Session::connect(&ScreenUrl::parse(&screen.url)?)?;
    let shot_ms = time(|| {
        session.with_frame(now() + Duration::from_secs(10), |f| {
            let shot = Shot::plan(f.width(), f.height(), &ShotSpec::default())?;
            png_file::encode(shot.width, shot.height, &render(f, &shot)).map(|_| ())
        })?
    })?;
    let click_ms = time(|| {
        let bytes: Vec<u8> = [1u8, 0]
            .iter()
            .flat_map(|&m| rfb_wire::pointer_event(m, 10, 10))
            .collect();
        session.send(&bytes)?;
        for _ in 0..2 {
            screen
                .pointer
                .recv_timeout(Duration::from_secs(2))
                .map_err(|e| Failure::new(Code::Engine, format!("bench click: {e}")))?;
        }
        Ok(())
    })?;
    let update = frame_update(W, H);
    let mut frame = Frame::new(u32::from(W), u32::from(H));
    let apply_ms = time(|| apply(&update, &mut frame))?;
    let list_ms = list_fifty()?;
    Ok(json!([
        { "id": "screenshot-held-2048", "ms": shot_ms, "about": "a screenshot of a held 2048x1536 frame at the default --max" },
        { "id": "click-round-trip", "ms": click_ms, "about": "a click from the client to the screen" },
        { "id": "raw-frame-2048", "ms": apply_ms, "about": "reading and applying a full Raw frame of 2048x1536" },
        { "id": "list-50", "ms": list_ms, "about": "listing 50 twins" },
    ]))
}

fn apply(update: &[u8], frame: &mut Frame) -> Result<(), Failure> {
    let mut reader = Reader::default();
    let mut at = 0;
    loop {
        match reader.next(update.get(at..).unwrap_or_default(), 4)? {
            Parse::Need(_) | Parse::Done(Event::UpdateEnd, _) => return Ok(()),
            Parse::Done(Event::Raw { x, y, w, h, data }, n) => {
                frame.apply_raw(x, y, w, h, data)?;
                at += n;
            }
            Parse::Done(_, n) => at += n,
        }
    }
}

fn list_fifty() -> Result<f64, Failure> {
    let home = std::env::temp_dir().join(format!("twin-bench-{}", std::process::id()));
    let twins = Twins::new(home.clone());
    for i in 0..50 {
        twins.attach(
            &format!("twin-{i:02}"),
            "vnc://127.0.0.1:1",
            Some("tcp://127.0.0.1:1"),
            twin_core::record::Os::Macos,
        )?;
    }
    let ms = time(|| twins.all_details().map(|_| ()));
    let _ = std::fs::remove_dir_all(&home);
    ms
}
