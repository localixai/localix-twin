//! `twin do` (docs/CONTRACT.md T48): a list of steps run in order in one screen session, so an
//! agent drives a whole sequence in one call and a film keeps one even pace. Steps are read whole
//! before any runs; the first failure stops the rest and names its step.

use crate::clock::{ms_since, now, sleep_until};
use crate::screen::Session;
use crate::twins::{Space, Twins};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Duration;
use twin_core::code::Failure;
use twin_core::geometry::ShotSpec;
use twin_core::steps::{Action, Step};

/// What a run of steps did: each step's answer, then the whole time.
pub struct Done {
    /// One answer a step, in order.
    pub steps: Vec<Value>,
    /// The PNG of the last screenshot step, if any, for a front end that shows it.
    pub last_png: Option<Vec<u8>>,
    /// How long it all took.
    pub ms: u64,
}

impl Twins {
    /// Runs `steps` on twin `name`.
    ///
    /// # Errors
    /// The failing step's error, its message prefixed with the step's index and what was done.
    pub fn run_steps(&mut self, name: &str, steps: &[Step]) -> Result<Done, Failure> {
        self.in_one_session(name, |t| t.run_each(name, steps))
    }

    fn run_each(&mut self, name: &str, steps: &[Step]) -> Result<Done, Failure> {
        let start = now();
        let mut done = Done {
            steps: Vec::with_capacity(steps.len()),
            last_png: None,
            ms: 0,
        };
        self.can_type_all(name, steps)?;
        for (i, step) in steps.iter().enumerate() {
            let t = now();
            let answer = self.step(name, step, &mut done.last_png).map_err(|mut e| {
                e.message = format!("step {i} failed after {i} done: {}", e.message);
                e
            })?;
            let mut answer = answer;
            if let Value::Object(o) = &mut answer {
                o.insert("step".into(), json!(i));
                o.insert("ms".into(), json!(ms_since(t)));
            }
            done.steps.push(answer);
        }
        done.ms = ms_since(start);
        Ok(done)
    }

    /// Checks the text of every step before the first runs, so a refusal never comes half way. A
    /// screen that cannot be reached is left to the step that needs it, which says so.
    fn can_type_all(&mut self, name: &str, steps: &[Step]) -> Result<(), Failure> {
        let mut texts = steps
            .iter()
            .enumerate()
            .filter_map(|(i, s)| match &s.action {
                Action::Type { text, .. } => Some((i, text)),
                Action::Move { .. }
                | Action::Click { .. }
                | Action::Drag { .. }
                | Action::Scroll { .. }
                | Action::Key { .. }
                | Action::Wait { .. }
                | Action::Pause { .. }
                | Action::Screenshot { .. } => None,
            })
            .peekable();
        if texts.peek().is_none() {
            return Ok(());
        }
        let rec = self.record(name)?;
        let Ok(keymap) = self.session(&rec).map(Session::keymap) else {
            return Ok(());
        };
        for (i, text) in texts {
            keymap.can_type(text).map_err(|mut e| {
                e.message = format!("step {i} failed after 0 done: {}", e.message);
                e
            })?;
        }
        Ok(())
    }

    fn step(
        &mut self,
        name: &str,
        step: &Step,
        png: &mut Option<Vec<u8>>,
    ) -> Result<Value, Failure> {
        let space = if step.screen_space {
            Space::Screen
        } else {
            Space::Shot
        };
        Ok(match &step.action {
            Action::Move { at } => {
                let ((x, y), _) = self.move_to(name, *at, step.glide_ms, space)?;
                json!({ "move": [x, y] })
            }
            Action::Click { at, button, double } => {
                let (x, y) = match step.glide_ms {
                    Some(g) => self.click_gliding(name, *at, *button, *double, space, g)?.0,
                    None => self.click(name, *at, *button, *double, space)?.0,
                };
                json!({ "click": [x, y] })
            }
            Action::Drag { from, to } => {
                match step.glide_ms {
                    Some(g) => self
                        .drag_gliding(name, *from, *to, space, g)
                        .map(|_ms| ())?,
                    None => self.drag(name, *from, *to, space)?,
                }
                json!({ "drag": true })
            }
            Action::Scroll { at, dy, dx } => {
                self.scroll(name, *at, *dy, *dx, space)?;
                json!({ "scroll": dy })
            }
            Action::Type { text, cps } => {
                match cps {
                    Some(c) => self.type_paced(name, text, *c).map(|_ms| ())?,
                    None => self.type_text(name, text)?,
                }
                json!({ "typed": text.chars().count() })
            }
            Action::Key { combo } => {
                self.key(name, combo)?;
                json!({ "key": combo })
            }
            Action::Wait {
                idle_ms,
                timeout_ms,
            } => {
                self.wait(
                    name,
                    Duration::from_millis(*idle_ms),
                    Duration::from_millis(*timeout_ms),
                )?;
                json!({ "wait": idle_ms })
            }
            Action::Pause { ms } => {
                sleep_until(now() + Duration::from_millis(u64::from(*ms)));
                json!({ "pause": ms })
            }
            Action::Screenshot { max, out } => {
                let spec = ShotSpec {
                    max: max.unwrap_or(ShotSpec::default().max),
                    ..ShotSpec::default()
                };
                let shot =
                    self.screenshot(name, &spec, Space::Shot, out.as_ref().map(PathBuf::from))?;
                let answer = json!({
                    "path": shot.path, "width": shot.shot.width, "height": shot.shot.height,
                    "screenWidth": shot.shot.screen_width, "screenHeight": shot.shot.screen_height,
                });
                *png = Some(shot.png);
                answer
            }
        })
    }
}
