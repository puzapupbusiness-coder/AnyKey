//! A list of steps that the user described in words or put together by hand.

use crate::{
    engine::wait_until,
    input::{Button, Direction, Input},
    keys::{self, KeyCode},
};
use serde::{Deserialize, Serialize};
use std::{
    thread,
    time::{Duration, Instant},
};

const PAUSE: Duration = Duration::from_millis(40);
const HOUR: u64 = 3_600_000;
/// Wheel notches of one swipe.
const NOTCHES: usize = 5;
/// Long texts are typed in parts, so that they can be stopped.
const CHARS: usize = 16;

/// Times are in milliseconds; `gap` is the time from one press to the next.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum Step {
    /// A web address or the name of an app.
    Open {
        #[serde(default)]
        target: String,
    },
    /// Presses the keys together.
    Key {
        #[serde(default)]
        keys: Vec<String>,
        #[serde(default)]
        hold: u64,
        #[serde(default = "one")]
        times: u64,
        #[serde(default = "default_gap")]
        gap: u64,
    },
    Type {
        #[serde(default)]
        text: String,
    },
    Click {
        #[serde(default)]
        button: Button,
        /// Whether to click at `x`, `y` instead of where the mouse is.
        #[serde(default)]
        at: bool,
        #[serde(default)]
        x: i32,
        #[serde(default)]
        y: i32,
        #[serde(default)]
        hold: u64,
        #[serde(default = "one")]
        times: u64,
        #[serde(default = "default_gap")]
        gap: u64,
    },
    /// Turns the mouse wheel.
    Swipe {
        #[serde(default)]
        dir: Direction,
    },
    Wait {
        #[serde(default)]
        ms: u64,
    },
}

fn one() -> u64 {
    1
}

fn default_gap() -> u64 {
    100
}

/// Opens an address or app and says whether that worked. The second argument
/// tells whether the macro is still running.
pub type Opener = dyn Fn(&str, &dyn Fn() -> bool) -> Result<(), String> + Send + Sync;

pub struct Player<'a> {
    pub input: &'a dyn Input,
    pub open: &'a Opener,
    pub active: &'a dyn Fn() -> bool,
}

impl Player<'_> {
    /// Runs all steps once. The error is the target that could not be opened.
    pub fn run(&self, steps: &[Step], reached: impl Fn(usize)) -> Result<(), String> {
        for (index, step) in steps.iter().enumerate() {
            if !(self.active)() {
                break;
            }
            reached(index);
            self.step(step)?;
            self.wait(PAUSE);
        }
        Ok(())
    }

    fn step(&self, step: &Step) -> Result<(), String> {
        let input = self.input;
        match step {
            Step::Open { target } => {
                if let Err(error) = (self.open)(target, self.active) {
                    if (self.active)() {
                        eprintln!("could not open {target}: {error}");
                        return Err(target.clone());
                    }
                }
            }
            Step::Key { keys, hold, times, gap } => {
                let keys: Vec<KeyCode> = keys.iter().filter_map(|k| keys::lookup(k)).collect();
                if keys.is_empty() {
                    return Ok(());
                }
                self.repeat(*hold, *times, *gap, |_, down| {
                    if down {
                        keys.iter().for_each(|&k| input.key(k, true));
                    } else {
                        keys.iter().rev().for_each(|&k| input.key(k, false));
                    }
                });
            }
            Step::Click { button, at, x, y, hold, times, gap } => {
                let at = at.then_some((*x, *y));
                let double = *times == 2 && *gap < 300;
                self.repeat(*hold, *times, *gap, |n, down| {
                    if let (true, Some((x, y))) = (down, at) {
                        input.move_to(x, y);
                    }
                    input.button(*button, down, if double { n } else { 1 }, at);
                });
            }
            Step::Type { text } => self.type_text(text),
            Step::Swipe { dir } => {
                for _ in 0..NOTCHES {
                    if (self.active)() {
                        input.scroll(*dir);
                        self.wait(Duration::from_millis(20));
                    }
                }
            }
            Step::Wait { ms } => self.wait(Duration::from_millis((*ms).min(24 * HOUR))),
        }
        Ok(())
    }

    /// Presses and releases; a press is always followed by its release, even after a stop.
    fn repeat(&self, hold: u64, times: u64, gap: u64, press: impl Fn(u8, bool)) {
        let gap = Duration::from_millis(gap.clamp(1, HOUR));
        // Some games miss zero-length presses, so hold briefly, scaled to the speed.
        let hold = match hold {
            0 => (gap / 3).min(Duration::from_millis(12)),
            ms => Duration::from_millis(ms.min(HOUR)),
        };
        let gap = gap.max(hold + Duration::from_millis(5).min(hold));
        let times = times.clamp(1, 1_000_000);
        let mut next = Instant::now();
        for n in 1..=times {
            if !(self.active)() {
                return;
            }
            press(n.min(2) as u8, true);
            wait_until(Instant::now() + hold, self.active);
            press(n.min(2) as u8, false);
            if n < times {
                // Fixed schedule: small delays do not add up, and a long stall causes no burst.
                next += gap;
                let now = Instant::now();
                if now > next + Duration::from_millis(50) {
                    next = now;
                }
                // Even when late, the release must last long enough to be noticed.
                thread::sleep(Duration::from_millis(1));
                wait_until(next, self.active);
            }
        }
    }

    fn type_text(&self, text: &str) {
        let enter = keys::lookup("Enter").expect("Enter is in the table");
        for (n, line) in text.replace("\r\n", "\n").split('\n').enumerate() {
            if n > 0 && (self.active)() {
                self.input.key(enter, true);
                thread::sleep(Duration::from_millis(12));
                self.input.key(enter, false);
                self.wait(Duration::from_millis(12));
            }
            let chars: Vec<char> = line.chars().collect();
            for part in chars.chunks(CHARS) {
                if !(self.active)() {
                    return;
                }
                self.input.text(&part.iter().collect::<String>());
                self.wait(Duration::from_millis(12));
            }
        }
    }

    fn wait(&self, time: Duration) {
        wait_until(Instant::now() + time, self.active);
    }
}
