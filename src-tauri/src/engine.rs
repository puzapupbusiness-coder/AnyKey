//! Macro engine: every macro runs on its own thread, independent of the others.

use crate::{
    input::{Button, Input},
    keys,
};
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        atomic::{AtomicU64, Ordering::SeqCst},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Left,
    Right,
    Key,
}

pub const KINDS: [Kind; 3] = [Kind::Left, Kind::Right, Kind::Key];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MacroConfig {
    pub hours: u32,
    pub minutes: u32,
    pub seconds: u32,
    pub millis: u32,
    pub jitter_on: bool,
    pub jitter: u32,
    pub double: bool,
    pub limit_on: bool,
    pub limit: u32,
    pub fixed_on: bool,
    pub x: i32,
    pub y: i32,
    pub key_code: String,
    pub key_label: String,
    pub hotkey: String,
}

impl Default for MacroConfig {
    fn default() -> Self {
        Self {
            hours: 0,
            minutes: 0,
            seconds: 0,
            millis: 100,
            jitter_on: false,
            jitter: 20,
            double: false,
            limit_on: false,
            limit: 100,
            fixed_on: false,
            x: 0,
            y: 0,
            key_code: "KeyE".into(),
            key_label: "E".into(),
            hotkey: "F6".into(),
        }
    }
}

impl MacroConfig {
    /// Time between two repeats; at least 1 ms.
    pub fn interval(&self) -> Duration {
        let ms = u64::from(self.hours) * 3_600_000
            + u64::from(self.minutes) * 60_000
            + u64::from(self.seconds) * 1000
            + u64::from(self.millis);
        Duration::from_millis(ms.max(1))
    }

    fn next_interval(&self) -> Duration {
        let base = self.interval().as_millis() as u64;
        if !self.jitter_on || self.jitter == 0 {
            return Duration::from_millis(base);
        }
        let j = u64::from(self.jitter);
        Duration::from_millis(fastrand::u64(base.saturating_sub(j).max(1)..=base + j))
    }
}

#[derive(Default)]
struct Slot {
    /// 0 = stopped, anything else is the number of the current run.
    run: AtomicU64,
    count: AtomicU64,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Status {
    pub running: bool,
    pub count: u64,
}

pub struct Engine {
    input: Arc<dyn Input>,
    slots: Arc<[Slot; 3]>,
    next_run: AtomicU64,
}

impl Engine {
    pub fn new(input: Arc<dyn Input>) -> Self {
        Self { input, slots: Arc::default(), next_run: AtomicU64::new(1) }
    }

    pub fn cursor(&self) -> (i32, i32) {
        self.input.cursor()
    }

    pub fn status(&self, kind: Kind) -> Status {
        let slot = &self.slots[kind as usize];
        Status { running: slot.run.load(SeqCst) != 0, count: slot.count.load(SeqCst) }
    }

    pub fn start(&self, kind: Kind, config: MacroConfig) {
        let run = self.next_run.fetch_add(1, SeqCst);
        let slot = &self.slots[kind as usize];
        if slot.run.compare_exchange(0, run, SeqCst, SeqCst).is_err() {
            return; // already running
        }
        slot.count.store(0, SeqCst);
        let (input, slots) = (self.input.clone(), self.slots.clone());
        thread::spawn(move || {
            crate::input::raise_thread_priority();
            let slot = &slots[kind as usize];
            run_macro(kind, &config, &*input, slot, run);
            // Mark as stopped only if this is still our run.
            let _ = slot.run.compare_exchange(run, 0, SeqCst, SeqCst);
        });
    }

    pub fn stop(&self, kind: Kind) {
        self.slots[kind as usize].run.store(0, SeqCst);
    }

    pub fn stop_all(&self) {
        KINDS.into_iter().for_each(|k| self.stop(k));
    }
}

fn run_macro(kind: Kind, config: &MacroConfig, input: &dyn Input, slot: &Slot, run: u64) {
    let key = keys::lookup(&config.key_code);
    let active = || slot.run.load(SeqCst) == run;
    // Some games miss zero-length presses, so hold briefly, scaled to the speed.
    let presses = if kind != Kind::Key && config.double { 2 } else { 1 };
    let hold = (config.interval() / (presses * 2 + 1)).min(Duration::from_millis(12));

    let mut next = Instant::now();
    let mut done = 0u64;
    while active() {
        // When the system woke us up late, hold without sleeping so the next
        // oversleep does not add up and the macro catches up with its speed.
        let late = Instant::now() > next + Duration::from_micros(500);
        if kind != Kind::Key && config.fixed_on {
            input.move_to(config.x, config.y);
        }
        for nth in 1..=presses {
            press(kind, key, input, true, nth as u8);
            pause(hold, late);
            press(kind, key, input, false, nth as u8);
            if nth < presses {
                pause(hold, late);
            }
        }
        if !active() {
            return;
        }
        done += 1;
        slot.count.store(done, SeqCst);
        if config.limit_on && done >= u64::from(config.limit.max(1)) {
            return;
        }

        // Fixed schedule: small delays do not add up, and a long stall causes no burst.
        next += config.next_interval();
        let now = Instant::now();
        if now > next + Duration::from_millis(50) {
            next = now;
        }
        // React to stop quickly even during long waits.
        while active() {
            let left = next.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            thread::sleep(left.min(Duration::from_millis(25)));
        }
    }
}

fn pause(time: Duration, exact: bool) {
    if !exact {
        return thread::sleep(time);
    }
    let end = Instant::now() + time;
    while Instant::now() < end {
        thread::yield_now();
    }
}

fn press(kind: Kind, key: Option<keys::KeyCode>, input: &dyn Input, down: bool, nth: u8) {
    match kind {
        Kind::Left => input.button(Button::Left, down, nth),
        Kind::Right => input.button(Button::Right, down, nth),
        Kind::Key => {
            if let Some(key) = key {
                input.key(key, down);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Fake(Mutex<Vec<String>>);

    impl Input for Fake {
        fn cursor(&self) -> (i32, i32) {
            (0, 0)
        }
        fn move_to(&self, x: i32, y: i32) {
            self.0.lock().unwrap().push(format!("move {x},{y}"));
        }
        fn button(&self, b: Button, down: bool, nth: u8) {
            self.0.lock().unwrap().push(format!("{b:?} {down} {nth}"));
        }
        fn key(&self, k: keys::KeyCode, down: bool) {
            self.0.lock().unwrap().push(format!("key {} {down}", k.scan));
        }
    }

    fn limited(n: u32) -> MacroConfig {
        MacroConfig { millis: 1, limit_on: true, limit: n, ..Default::default() }
    }

    fn wait(engine: &Engine, kind: Kind) {
        let start = Instant::now();
        while engine.status(kind).running {
            assert!(start.elapsed() < Duration::from_secs(10), "macro did not stop");
            thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn interval_adds_units_and_never_hits_zero() {
        let c = MacroConfig { hours: 1, minutes: 2, seconds: 3, millis: 4, ..Default::default() };
        assert_eq!(c.interval().as_millis(), 3_723_004);
        let zero = MacroConfig { millis: 0, ..Default::default() };
        assert_eq!(zero.interval().as_millis(), 1);
    }

    #[test]
    fn jitter_stays_in_range() {
        let c = MacroConfig { millis: 10, jitter_on: true, jitter: 30, ..Default::default() };
        for _ in 0..1000 {
            let ms = c.next_interval().as_millis();
            assert!((1..=40).contains(&ms));
        }
    }

    #[test]
    fn limit_stops_after_exact_count() {
        let fake = Arc::new(Fake::default());
        let engine = Engine::new(fake.clone());
        engine.start(Kind::Left, limited(25));
        wait(&engine, Kind::Left);
        assert_eq!(engine.status(Kind::Left).count, 25);
        let log = fake.0.lock().unwrap();
        assert_eq!(log.len(), 50);
        assert_eq!(log[..2], ["Left true 1", "Left false 1"]);
    }

    #[test]
    fn double_click_at_fixed_point() {
        let fake = Arc::new(Fake::default());
        let engine = Engine::new(fake.clone());
        engine.start(Kind::Right, MacroConfig { double: true, fixed_on: true, x: 7, y: 9, ..limited(1) });
        wait(&engine, Kind::Right);
        assert_eq!(
            *fake.0.lock().unwrap(),
            ["move 7,9", "Right true 1", "Right false 1", "Right true 2", "Right false 2"]
        );
    }

    #[test]
    fn macros_run_independently_and_release_on_stop() {
        let fake = Arc::new(Fake::default());
        let engine = Engine::new(fake.clone());
        let fast = MacroConfig { millis: 2, ..Default::default() };
        engine.start(Kind::Left, fast.clone());
        engine.start(Kind::Key, fast);
        thread::sleep(Duration::from_millis(60));
        engine.stop(Kind::Left);
        assert!(!engine.status(Kind::Left).running);
        assert!(engine.status(Kind::Key).running);
        engine.stop_all();
        thread::sleep(Duration::from_millis(60));
        let log = fake.0.lock().unwrap();
        for name in ["Left", "key"] {
            let of = |d: &str| log.iter().filter(|l| l.starts_with(name) && l.contains(d)).count();
            assert!(of("true") > 1);
            assert_eq!(of("true"), of("false"), "{name} was left pressed");
        }
    }

    #[test]
    fn long_interval_stops_quickly_and_can_restart() {
        let engine = Engine::new(Arc::new(Fake::default()));
        let slow = MacroConfig { hours: 1, ..Default::default() };
        engine.start(Kind::Left, slow);
        thread::sleep(Duration::from_millis(30));
        engine.stop(Kind::Left);
        engine.start(Kind::Left, limited(3));
        wait(&engine, Kind::Left);
        assert_eq!(engine.status(Kind::Left).count, 3);
    }

    #[test]
    fn average_rate_is_close_to_target() {
        let engine = Engine::new(Arc::new(Fake::default()));
        let start = Instant::now();
        engine.start(Kind::Left, MacroConfig { millis: 5, ..limited(200) });
        wait(&engine, Kind::Left);
        let ms = start.elapsed().as_millis();
        assert!((950..1300).contains(&ms), "200 repeats took {ms} ms");
    }
}
