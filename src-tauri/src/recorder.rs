//! Turns what the user does into a recording that can be played back.

use crate::{
    input::{Button, Event},
    keys,
};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

const MAX_STEPS: usize = 200_000;
/// Mouse moves are kept at about 120 per second.
const MOVE_GAP: Duration = Duration::from_millis(8);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum Action {
    Key { code: String, down: bool },
    /// `nth`: 2 for the second click of a double click.
    Button { button: Button, down: bool, x: i32, y: i32, nth: u8 },
    Move { x: i32, y: i32 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step {
    /// Microseconds since the start.
    pub at: u64,
    #[serde(flatten)]
    pub action: Action,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Recording {
    /// Length in microseconds.
    pub length: u64,
    pub steps: Vec<Step>,
}

impl Recording {
    /// Number of key presses and clicks.
    pub fn presses(&self) -> usize {
        self.steps.iter().filter(|s| is_down(&s.action)).count()
    }
}

fn is_down(action: &Action) -> bool {
    matches!(action, Action::Key { down: true, .. } | Action::Button { down: true, .. })
}

/// How the user ended the recording. What they did for that is not part of it.
#[derive(Clone, Copy, PartialEq)]
pub enum End {
    /// Clicked the button in the window.
    Click,
    /// Pressed a shortcut.
    Shortcut { with_modifiers: bool },
}

pub struct Recorder {
    start: Instant,
    last_move: Duration,
    recording: Recording,
    /// Keys and buttons that are down, with the step that pressed them.
    held: Vec<(Held, usize)>,
    /// Shortcut keys, which are left out.
    ignore: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    Key(&'static str),
    Button(Button),
}

impl Recorder {
    pub fn new(ignore: Vec<String>) -> Self {
        Self {
            start: Instant::now(),
            last_move: Duration::ZERO,
            recording: Recording::default(),
            held: vec![],
            ignore,
        }
    }

    pub fn elapsed(&self) -> Duration {
        self.start.elapsed()
    }

    pub fn presses(&self) -> usize {
        self.recording.presses()
    }

    pub fn push(&mut self, event: Event) {
        self.push_at(event, self.start.elapsed());
    }

    fn push_at(&mut self, event: Event, at: Duration) {
        if self.recording.steps.len() >= MAX_STEPS {
            return;
        }
        let (held, down) = match event {
            Event::Key { code, down } if self.ignore.iter().all(|k| k != code) => (Held::Key(code), down),
            Event::Key { .. } => return,
            Event::Button { button, down, .. } => (Held::Button(button), down),
            Event::Move { x, y } => {
                if at >= self.last_move + MOVE_GAP {
                    self.last_move = at;
                    self.add(at, Action::Move { x, y });
                }
                return;
            }
        };
        let pressed = self.held.iter().position(|h| h.0 == held);
        match (down, pressed) {
            // Key repeat, or a key that was already down when recording began.
            (true, Some(_)) | (false, None) => return,
            (true, None) => self.held.push((held, self.recording.steps.len())),
            (false, Some(i)) => drop(self.held.remove(i)),
        }
        let action = match event {
            Event::Key { code, down } => Action::Key { code: code.into(), down },
            Event::Button { button, down, x, y } => {
                Action::Button { button, down, x, y, nth: self.nth_click(button, down, x, y, at) }
            }
            Event::Move { .. } => return,
        };
        self.add(at, action);
    }

    fn add(&mut self, at: Duration, action: Action) {
        self.recording.steps.push(Step { at: at.as_micros() as u64, action });
    }

    fn nth_click(&self, button: Button, down: bool, x: i32, y: i32, now: Duration) -> u8 {
        let last = self.recording.steps.iter().rev().find_map(|s| match s.action {
            Action::Button { button: b, down: true, x, y, nth } if b == button => Some((s.at, x, y, nth)),
            _ => None,
        });
        match last {
            Some((_, _, _, nth)) if !down => nth,
            Some((at, lx, ly, 1))
                if now.as_micros() as u64 - at < 400_000 && (lx - x).abs() <= 4 && (ly - y).abs() <= 4 =>
            {
                2
            }
            _ => 1,
        }
    }

    pub fn finish(self, end: End) -> Recording {
        let at = self.start.elapsed();
        self.finish_at(end, at)
    }

    fn finish_at(mut self, end: End, at: Duration) -> Recording {
        let mut length = at.as_micros() as u64;
        let steps = &mut self.recording.steps;
        if end == End::Click {
            // Cut everything from the click on the stop button.
            let click = steps.iter().rposition(|s| {
                matches!(s.action, Action::Button { button: Button::Left, down: true, .. })
            });
            if let Some(click) = click {
                length = steps[click].at;
                steps.truncate(click);
                self.held.retain(|h| h.1 < click);
            }
        }
        let mut drop_steps = vec![];
        for &(held, index) in &self.held {
            let action = match held {
                Held::Key(code)
                    if end == End::Shortcut { with_modifiers: true } && keys::is_modifier(code) =>
                {
                    drop_steps.push(index);
                    continue;
                }
                Held::Key(code) => Action::Key { code: code.into(), down: false },
                Held::Button(button) => {
                    let Action::Button { x, y, nth, .. } = steps[index].action else { continue };
                    Action::Button { button, down: false, x, y, nth }
                }
            };
            steps.push(Step { at: length, action });
        }
        drop_steps.sort_unstable();
        for index in drop_steps.into_iter().rev() {
            steps.remove(index);
        }
        self.recording.length = length;
        self.recording
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }
    fn key(code: &'static str, down: bool) -> Event {
        Event::Key { code, down }
    }
    fn click(down: bool, x: i32) -> Event {
        Event::Button { button: Button::Left, down, x, y: 5 }
    }
    fn record(events: &[(u64, Event)], end: End, at: u64) -> Recording {
        let mut r = Recorder::new(vec!["F10".into()]);
        events.iter().for_each(|&(t, e)| r.push_at(e, ms(t)));
        r.finish_at(end, ms(at))
    }
    fn names(r: &Recording) -> Vec<String> {
        r.steps
            .iter()
            .map(|s| match &s.action {
                Action::Key { code, down } => format!("{} {code} {down}", s.at / 1000),
                Action::Button { down, x, nth, .. } => format!("{} click{nth} {x} {down}", s.at / 1000),
                Action::Move { x, .. } => format!("{} move {x}", s.at / 1000),
            })
            .collect()
    }
    const PLAIN: End = End::Shortcut { with_modifiers: false };

    #[test]
    fn leaves_out_repeats_shortcuts_and_releases_without_press() {
        let r = record(
            &[
                (1, key("Enter", false)),
                (10, key("KeyW", true)),
                (20, key("KeyW", true)),
                (30, key("KeyW", false)),
                (40, key("F10", true)),
            ],
            PLAIN,
            50,
        );
        assert_eq!(names(&r), ["10 KeyW true", "30 KeyW false"]);
        assert_eq!((r.length, r.presses()), (50_000, 1));
    }

    #[test]
    fn stop_click_is_cut_and_held_keys_are_released() {
        let r = record(
            &[
                (5, key("KeyD", true)),
                (10, click(true, 1)),
                (20, click(false, 1)),
                (900, click(true, 300)),
                (950, click(false, 300)),
            ],
            End::Click,
            960,
        );
        assert_eq!(names(&r), ["5 KeyD true", "10 click1 1 true", "20 click1 1 false", "900 KeyD false"]);
        assert_eq!(r.length, 900_000);
    }

    #[test]
    fn modifiers_of_the_stop_shortcut_are_dropped() {
        let events = [(5, key("KeyA", true)), (9, key("KeyA", false)), (20, key("ControlLeft", true))];
        let r = record(&events, End::Shortcut { with_modifiers: true }, 30);
        assert_eq!(names(&r), ["5 KeyA true", "9 KeyA false"]);
        // With a plain shortcut the user really held the key.
        assert_eq!(record(&events, PLAIN, 30).steps.len(), 4);
    }

    #[test]
    fn finds_double_clicks_and_thins_out_moves() {
        let mut events = vec![(0, click(true, 1)), (50, click(false, 1)), (100, click(true, 2)), (150, click(false, 2))];
        events.extend([(700, click(true, 2)), (750, click(false, 2))]);
        events.extend((0..16).map(|i| (800 + i, Event::Move { x: i as i32, y: 0 })));
        let r = record(&events, PLAIN, 900);
        assert_eq!(names(&r)[2..], ["100 click2 2 true", "150 click2 2 false", "700 click1 2 true", "750 click1 2 false", "800 move 0", "808 move 8"]);
    }

    #[test]
    fn survives_saving() {
        let r = record(&[(1, key("KeyW", true)), (2, click(true, 3)), (9, Event::Move { x: 1, y: 2 })], PLAIN, 20);
        assert_eq!(serde_json::from_str::<Recording>(&serde_json::to_string(&r).unwrap()).unwrap(), r);
    }
}
