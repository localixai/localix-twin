//! Where the live camera goes (T51): from the acts of a recording, one crop per frame. It comes in
//! towards a press a little before it, on the middle of the press's shot (`camera_shots`), so
//! presses near each other keep it still, keeps a typed line in view with room to its right, follows
//! the pointer only as far as needed to keep it near the middle, and goes back out once things
//! are quiet; actions close together keep it in. Every move goes through two critically damped
//! springs in a row, solved exactly, so it starts and ends softly at any frame rate. The position
//! is a share of the room the crop has to move in, so a crop changing size never meets the frame's
//! edge. Pure: the same acts always give the same film.

use crate::camera::{Act, Area, Crop, KEY_MS, Lens};
use crate::camera_shots;

/// How long before a press or typing the camera starts to come in.
const LEAD_MS: f64 = 900.0;
/// How long after the last press or keystroke it stays in.
const HOLD_MS: f64 = 1600.0;
/// Two busy stretches closer than this are one: the camera stays in between.
const MERGE_MS: f64 = 1500.0;
/// How far ahead of the frame it looks for the pointer, so it moves before the pointer gets there.
const LOOK_MS: f64 = 300.0;
/// Each pan spring's stiffness, radians a second; two in a row settle in about 0.8 s.
const PAN: f64 = 9.0;
/// Each zoom spring's: two settle in about 0.8 s, so the camera is in by the press.
const ZOOM: f64 = 8.5;
/// The share of the crop around its centre the pointer may roam before the camera follows.
const DEADZONE: f64 = 0.5;
/// The room kept around typed text, a share of the crop on each side.
const MARGIN: f64 = 0.08;
/// Where the caret sits across the crop while a line too long for it is typed: the text already
/// there on its left, room for the next words on its right.
const CARET_ACROSS: f64 = 0.75;
/// And down, for text taller than the crop.
const CARET_DOWN: f64 = 0.6;
/// How much larger than what a key changed the crop showing it is.
const FIT_ROOM: f64 = 1.3;
/// How soon after a key a press decides which part of a wide change the camera shows.
const NEXT_MS: f64 = 3000.0;

/// A critically damped spring, stepped exactly: the same path whatever the frame rate.
#[derive(Clone, Copy, Debug)]
struct Spring {
    at: f64,
    speed: f64,
}

impl Spring {
    const fn new(at: f64) -> Self {
        Self { at, speed: 0.0 }
    }

    fn step(&mut self, goal: f64, omega: f64, dt: f64) {
        let y = self.at - goal;
        let e = (-omega * dt).exp();
        let push = (self.speed + omega * y) * dt;
        self.at = goal + (y + push) * e;
        self.speed = (self.speed - omega * push) * e;
    }
}

/// Two springs in a row: the second follows the first, so a move eases in as well as out.
#[derive(Clone, Copy, Debug)]
struct Smooth {
    lead: Spring,
    follow: Spring,
    omega: f64,
}

impl Smooth {
    const fn new(at: f64, omega: f64) -> Self {
        Self {
            lead: Spring::new(at),
            follow: Spring::new(at),
            omega,
        }
    }

    fn step(&mut self, goal: f64, dt: f64) -> f64 {
        self.lead.step(goal, self.omega, dt);
        self.follow.step(self.lead.at, self.omega, dt);
        self.follow.at
    }
}

/// The stretches during which something is being done, merged where they nearly touch.
fn busy_spans(acts: &[Act]) -> Vec<(f64, f64)> {
    let mut spans: Vec<(f64, f64)> = acts
        .iter()
        .filter_map(|a| match *a {
            Act::Press { t, .. } => Some((t - LEAD_MS, t + HOLD_MS)),
            Act::Type { t, until, .. } => Some((t - LEAD_MS, until.max(t) + HOLD_MS)),
            Act::Point { .. } => None,
        })
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut merged: Vec<(f64, f64)> = Vec::new();
    for (from, to) in spans {
        match merged.last_mut() {
            Some(last) if from <= last.1 + MERGE_MS => last.1 = last.1.max(to),
            Some(_) | None => merged.push((from, to)),
        }
    }
    merged
}

/// Where to look along one axis to film text from `lo` to `hi` with a crop of `size`: all of it
/// when it fits, else the caret, `p` of the way through, at `caret` across the crop, never
/// leaving more than the margin past either end.
fn along(lo: f64, hi: f64, p: f64, size: f64, caret: f64) -> f64 {
    let margin = size * MARGIN;
    if hi - lo + 2.0 * margin <= size {
        return f64::midpoint(lo, hi);
    }
    let at = (hi - lo).mul_add(p, lo);
    let left = (at - size * caret).clamp(lo - margin, hi + margin - size);
    left + size / 2.0
}

/// Where to look while text is typed into `area`, `p` of the way through the typing.
fn typing(area: Area, p: f64, crop: (f64, f64)) -> (f64, f64) {
    (
        along(area.x0, area.x1, p, crop.0, CARET_ACROSS),
        along(area.y0, area.y1, p, crop.1, CARET_DOWN),
    )
}

/// Where an act points the camera, and, for a key, all of what it changed, to be shown whole.
type Focus = ((f64, f64), Option<Area>);

/// What the camera should look at, if an action decides it at `t`: the press or typing whose
/// stretch began last; a press at the middle of its shot (`shots`), typing at the text it made
/// when the video shows where, else at its shot.
fn act_focus(
    acts: &[Act],
    shots: &[Option<(f64, f64)>],
    t: f64,
    crop: (f64, f64),
) -> Option<Focus> {
    let mut best: Option<(f64, Focus)> = None;
    for (i, a) in acts.iter().enumerate() {
        let shot = shots.get(i).copied().flatten();
        let (from, to, focus) = match *a {
            Act::Press { t: at, x, y } => {
                (at - LEAD_MS, at + HOLD_MS, (shot.unwrap_or((x, y)), None))
            }
            Act::Type {
                t: at,
                until,
                area: Some(area),
            } if until - at < KEY_MS => {
                let mid = (
                    f64::midpoint(area.x0, area.x1),
                    f64::midpoint(area.y0, area.y1),
                );
                (at, at + HOLD_MS, (mid, Some(area)))
            }
            Act::Type { t: at, until, area } => {
                let p = if until > at {
                    ((t - at) / (until - at)).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let focus = match area {
                    Some(area) => typing(area, p, crop),
                    None => match shot.or_else(|| place_before(acts, at)) {
                        Some(place) => place,
                        None => continue,
                    },
                };
                (at - LEAD_MS, until.max(at) + HOLD_MS, (focus, None))
            }
            Act::Point { .. } => continue,
        };
        if t >= from && t <= to && best.is_none_or(|b| from >= b.0) {
            best = Some((from, focus));
        }
    }
    best.map(|b| b.1)
}

/// Where the next press after `t` is, if one comes soon.
fn next_press(acts: &[Act], t: f64) -> Option<(f64, f64)> {
    acts.iter().find_map(|a| match *a {
        Act::Press { t: at, x, y } if at > t && at - t <= NEXT_MS => Some((x, y)),
        Act::Press { .. } | Act::Point { .. } | Act::Type { .. } => None,
    })
}

/// Where to look to show what a key changed, `a`, with a crop of `crop`: its middle when it fits;
/// when it is wider or taller, the part of it where the next press will be, so a window that
/// opened is filmed rather than the empty middle between it and what closed.
fn within(a: Area, crop: (f64, f64), next: Option<(f64, f64)>) -> (f64, f64) {
    let axis = |lo: f64, hi: f64, size: f64, want: Option<f64>| {
        let mid = f64::midpoint(lo, hi);
        match want {
            Some(w) if hi - lo > size => w.clamp(lo + size / 2.0, hi - size / 2.0),
            Some(_) | None => mid,
        }
    };
    (
        axis(a.x0, a.x1, crop.0, next.map(|n| n.0)),
        axis(a.y0, a.y1, crop.1, next.map(|n| n.1)),
    )
}

/// Where typing at `t` began: the last press or pointer place at or before it.
fn place_before(acts: &[Act], t: f64) -> Option<(f64, f64)> {
    acts.iter()
        .filter(|a| a.at() <= t)
        .filter_map(|a| match *a {
            Act::Point { t, x, y } | Act::Press { t, x, y } => Some((t, x, y)),
            Act::Type { .. } => None,
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, x, y)| (x, y))
}

/// How close the camera may come and still show all of what a key changed, with room around it:
/// as close as the lens goes for a small change, all the way out for one across the screen.
fn fit_scale(a: Area, base: (f64, f64), top: f64) -> f64 {
    let (w, h) = (
        (a.x1 - a.x0).max(1.0) * FIT_ROOM,
        (a.y1 - a.y0).max(1.0) * FIT_ROOM,
    );
    (base.0 / w).min(base.1 / h).clamp(1.0, top)
}

/// The share of the room a crop of `size` has in `whole` that puts its centre at `centre`.
fn share(centre: f64, size: f64, whole: f64) -> f64 {
    let room = whole - size;
    if room <= 1e-9 {
        0.5
    } else {
        ((centre - size / 2.0) / room).clamp(0.0, 1.0)
    }
}

/// What the camera films, one crop per frame of `fps` for `ms`, of a `w`×`h` video whose acts
/// were taken on a `sw`×`sh` screen.
#[must_use]
pub fn path(
    acts: &[Act],
    lens: Lens,
    video: (u32, u32),
    screen: (u32, u32),
    ms: u64,
    fps: u32,
) -> Vec<Crop> {
    let (vw, vh) = (f64::from(video.0.max(1)), f64::from(video.1.max(1)));
    let (kx, ky) = (
        vw / f64::from(screen.0.max(1)),
        vh / f64::from(screen.1.max(1)),
    );
    let acts: Vec<Act> = acts.iter().map(|a| scaled(*a, kx, ky)).collect();
    let spans = busy_spans(&acts);
    let (bw, bh) = match lens.aspect.ratio() {
        Some(r) if vw / vh > r => (vh * r, vh),
        Some(r) => (vw, vw / r),
        None => (vw, vh),
    };
    let fps = f64::from(fps.max(1));
    #[expect(
        clippy::cast_precision_loss,
        reason = "a film's length in ms, far below 2^52"
    )]
    let frames = ((ms as f64) * fps / 1000.0).ceil().max(1.0);
    let dt = 1.0 / fps;
    let top = lens.zoom.max(1.0);
    let shots = camera_shots::centers(&acts, (bw / top, bh / top), |t| place_before(&acts, t));
    let mut focus = place_before(&acts, LOOK_MS).unwrap_or((vw / 2.0, vh / 2.0));
    let mut state: Option<(Smooth, Smooth, Smooth)> = None;
    let mut out = Vec::new();
    let mut i = 0.0;
    while i < frames {
        let t = i * 1000.0 / fps;
        let scale = if spans.iter().any(|s| t >= s.0 && t <= s.1) {
            top
        } else {
            1.0
        };
        let (mut tw, mut th) = (bw / scale, bh / scale);
        let mut scale = scale;
        if let Some((f, fit)) = act_focus(&acts, &shots, t, (tw, th)) {
            focus = f;
            if let Some(a) = fit {
                scale = fit_scale(a, (bw, bh), top);
                (tw, th) = (bw / scale, bh / scale);
                focus = within(a, (tw, th), next_press(&acts, t));
            }
        } else if let Some(p) = place_before(&acts, t + LOOK_MS) {
            let roam = (tw * DEADZONE / 2.0, th * DEADZONE / 2.0);
            let (dx, dy) = (p.0 - focus.0, p.1 - focus.1);
            focus.0 += dx - dx.clamp(-roam.0, roam.0);
            focus.1 += dy - dy.clamp(-roam.1, roam.1);
        }
        let goal = (share(focus.0, tw, vw), share(focus.1, th, vh), scale.ln());
        let (ux, uy, z) = match &mut state {
            None => {
                state = Some((
                    Smooth::new(goal.0, PAN),
                    Smooth::new(goal.1, PAN),
                    Smooth::new(goal.2, ZOOM),
                ));
                goal
            }
            Some((sx, sy, sz)) => (
                sx.step(goal.0, dt),
                sy.step(goal.1, dt),
                sz.step(goal.2, dt),
            ),
        };
        let s = z.exp().clamp(1.0, top);
        let (w, h) = (bw / s, bh / s);
        let (x, y) = (ux.clamp(0.0, 1.0) * (vw - w), uy.clamp(0.0, 1.0) * (vh - h));
        out.push(Crop { x, y, w, h });
        i += 1.0;
    }
    out
}

fn scaled(a: Act, kx: f64, ky: f64) -> Act {
    match a {
        Act::Point { t, x, y } => Act::Point {
            t,
            x: x * kx,
            y: y * ky,
        },
        Act::Press { t, x, y } => Act::Press {
            t,
            x: x * kx,
            y: y * ky,
        },
        Act::Type { t, until, area } => Act::Type {
            t,
            until,
            area: area.map(|a| a.scaled(kx, ky)),
        },
    }
}

#[cfg(test)]
#[path = "camera_path_tests.rs"]
mod tests;
