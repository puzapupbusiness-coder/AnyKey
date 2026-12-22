//! Macro engine: every macro runs on its own thread, independent of the others.

use crate::{
    input::{Button, Input},
    keys,
    recorder::{Action, Recording},
    task::{Opener, Player, Step},
};
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        atomic::{AtomicU64, AtomicUsize, Ordering::SeqCst},
        Arc, Mutex,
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
    /// Plays the recording.
    Record,
    /// Runs the steps of a task.
    Task,
}

pub const KINDS: [Kind; 5] = [Kind::Left, Kind::Right, Kind::Key, Kind::Record, Kind::Task];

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
    /// Playback speed; recordings only.
    pub speed: f64,
    /// Also play back mouse movement; recordings only.
    pub moves: bool,
    /// What the user wrote; tasks only.
    pub prompt: String,
    /// Tasks only.
    pub steps: Vec<Step>,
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
            speed: 1.0,
            moves: true,
            prompt: String::new(),
            steps: vec![],
        }
    }
}

impl MacroConfig {
    /// A new task runs once.
    pub fn task() -> Self {
        Self { hotkey: "F4".into(), limit_on: true, limit: 1, ..Default::default() }
    }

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

/// How far the task got.
#[derive(Default)]
struct Progress {
    step: AtomicUsize,
    error: Mutex<Option<String>>,
}

pub struct Engine {
    input: Arc<dyn Input>,
    open: Arc<Opener>,
    progress: Arc<Progress>,
    slots: Arc<[Slot; KINDS.len()]>,
    next_run: AtomicU64,
}

impl Engine {
    pub fn new(input: Arc<dyn Input>) -> Self {
        Self {
            input,
            open: Arc::new(crate::open::open),
            progress: Arc::default(),
            slots: Arc::default(),
            next_run: AtomicU64::new(1),
        }
    }

    pub fn cursor(&self) -> (i32, i32) {
        self.input.cursor()
    }

    pub fn status(&self, kind: Kind) -> Status {
        let slot = &self.slots[kind as usize];
        Status { running: slot.run.load(SeqCst) != 0, count: slot.count.load(SeqCst) }
    }

    pub fn any_running(&self) -> bool {
        KINDS.into_iter().any(|k| self.status(k).running)
    }

    /// `delay`: wait before the first repeat.
    pub fn start(&self, kind: Kind, config: MacroConfig, delay: Duration) {
        self.launch(kind, move |input, slot, run| {
            thread::sleep(delay);
            run_macro(kind, &config, input, slot, run);
        });
    }

    pub fn play(&self, recording: Arc<Recording>, config: MacroConfig) {
        self.launch(Kind::Record, move |input, slot, run| {
            run_recording(&recording, &config, input, slot, run);
        });
    }

    pub fn start_task(&self, config: MacroConfig, delay: Duration) {
        let (open, progress) = (self.open.clone(), self.progress.clone());
        self.launch(Kind::Task, move |input, slot, run| {
            progress.step.store(0, SeqCst);
            *progress.error.lock().unwrap() = None;
            thread::sleep(delay);
            run_task(&config, input, &*open, &progress, slot, run);
        });
    }

    /// The step that runs now, or -1.
    pub fn task_step(&self) -> i64 {
        if self.status(Kind::Task).running { self.progress.step.load(SeqCst) as i64 } else { -1 }
    }

    /// What the last task could not open.
    pub fn task_error(&self) -> Option<String> {
        self.progress.error.lock().unwrap().clone()
    }

    fn launch(&self, kind: Kind, work: impl FnOnce(&dyn Input, &Slot, u64) + Send + 'static) {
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
            work(&*input, slot, run);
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
        let at = (kind != Kind::Key && config.fixed_on).then_some((config.x, config.y));
        if let Some((x, y)) = at {
            input.move_to(x, y);
        }
        for nth in 1..=presses {
            press(kind, key, input, true, nth as u8, at);
            pause(hold, late);
            press(kind, key, input, false, nth as u8, at);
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
        wait_until(next, &active);
    }
}

fn run_recording(recording: &Recording, config: &MacroConfig, input: &dyn Input, slot: &Slot, run: u64) {
    let active = || slot.run.load(SeqCst) == run;
    let speed = if config.speed.is_finite() { config.speed.clamp(0.1, 10.0) } else { 1.0 };
    let scaled = |micros: u64| Duration::from_secs_f64(micros as f64 / 1e6 / speed);
    let mut start = Instant::now();
    let mut done = 0u64;
    while active() && !recording.steps.is_empty() {
        // What is down now, so that nothing stays pressed after a stop.
        let mut held: Vec<&Action> = vec![];
        for step in &recording.steps {
            if !config.moves && matches!(step.action, Action::Move { .. }) {
                continue;
            }
            wait_until(start + scaled(step.at), &active);
            if !active() {
                break;
            }
            play(&step.action, None, config.moves, input);
            match &step.action {
                Action::Key { code, down } => {
                    held.retain(|a| !matches!(a, Action::Key { code: c, .. } if c == code));
                    if *down {
                        held.push(&step.action);
                    }
                }
                Action::Button { button, down, .. } => {
                    held.retain(|a| !matches!(a, Action::Button { button: b, .. } if b == button));
                    if *down {
                        held.push(&step.action);
                    }
                }
                Action::Move { .. } => {}
            }
        }
        held.into_iter().rev().for_each(|a| play(a, Some(false), false, input));
        if !active() {
            return;
        }
        start += scaled(recording.length).max(Duration::from_millis(1));
        wait_until(start, &active);
        done += 1;
        slot.count.store(done, SeqCst);
        if config.limit_on && done >= u64::from(config.limit.max(1)) {
            return;
        }
        let now = Instant::now();
        if now > start + Duration::from_millis(50) {
            start = now;
        }
    }
}

fn run_task(config: &MacroConfig, input: &dyn Input, open: &Opener, progress: &Progress, slot: &Slot, run: u64) {
    let active = || slot.run.load(SeqCst) == run;
    let player = Player { input, open, active: &active };
    let mut done = 0u64;
    while active() && !config.steps.is_empty() {
        let result = player.run(&config.steps, |step| progress.step.store(step, SeqCst));
        if !active() {
            return;
        }
        if let Err(target) = result {
            *progress.error.lock().unwrap() = Some(target);
            return;
        }
        done += 1;
        slot.count.store(done, SeqCst);
        if config.limit_on && done >= u64::from(config.limit.max(1)) {
            return;
        }
    }
}

/// `press`: overrides whether the key or button goes down.
fn play(action: &Action, press: Option<bool>, moves: bool, input: &dyn Input) {
    match *action {
        Action::Key { ref code, down } => {
            if let Some(key) = keys::lookup(code) {
                input.key(key, press.unwrap_or(down));
            }
        }
        Action::Button { button, down, x, y, nth } => {
            if moves {
                input.move_to(x, y);
            }
            input.button(button, press.unwrap_or(down), nth, moves.then_some((x, y)));
        }
        Action::Move { x, y } => input.move_to(x, y),
    }
}

/// Reacts to stop quickly even during long waits.
pub fn wait_until(time: Instant, active: &dyn Fn() -> bool) {
    while active() {
        let left = time.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        thread::sleep(left.min(Duration::from_millis(25)));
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

fn press(kind: Kind, key: Option<keys::KeyCode>, input: &dyn Input, down: bool, nth: u8, at: Option<(i32, i32)>) {
    match kind {
        Kind::Left => input.button(Button::Left, down, nth, at),
        Kind::Right => input.button(Button::Right, down, nth, at),
        Kind::Key | Kind::Record | Kind::Task => {
            if let Some(key) = key {
                input.key(key, down);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Direction;

    #[derive(Default)]
    struct Fake(Mutex<Vec<String>>);

    impl Input for Fake {
        fn cursor(&self) -> (i32, i32) {
            (0, 0)
        }
        fn move_to(&self, x: i32, y: i32) {
            self.0.lock().unwrap().push(format!("move {x},{y}"));
        }
        fn button(&self, b: Button, down: bool, nth: u8, _: Option<(i32, i32)>) {
            self.0.lock().unwrap().push(format!("{b:?} {down} {nth}"));
        }
        fn key(&self, k: keys::KeyCode, down: bool) {
            self.0.lock().unwrap().push(format!("key {} {down}", k.scan));
        }
        fn text(&self, text: &str) {
            self.0.lock().unwrap().push(format!("text {text}"));
        }
        fn scroll(&self, direction: Direction) {
            self.0.lock().unwrap().push(format!("scroll {direction:?}"));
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

    /// Waits for what the macro should do; CI machines are too busy for fixed pauses.
    fn until(fake: &Fake, done: impl Fn(&[String]) -> bool) {
        let start = Instant::now();
        while !done(&fake.0.lock().unwrap()) {
            assert!(start.elapsed() < Duration::from_secs(10), "{:?}", fake.0.lock().unwrap());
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
        engine.start(Kind::Left, limited(25), Duration::ZERO);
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
        engine.start(Kind::Right, MacroConfig { double: true, fixed_on: true, x: 7, y: 9, ..limited(1) }, Duration::ZERO);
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
        engine.start(Kind::Left, fast.clone(), Duration::ZERO);
        engine.start(Kind::Key, fast, Duration::ZERO);
        let count = |log: &[String], name: &str, d: &str| log.iter().filter(|l| l.starts_with(name) && l.contains(d)).count();
        until(&fake, |log| ["Left", "key"].iter().all(|name| count(log, name, "true") > 1));
        engine.stop(Kind::Left);
        assert!(!engine.status(Kind::Left).running);
        assert!(engine.status(Kind::Key).running);
        engine.stop_all();
        until(&fake, |log| ["Left", "key"].iter().all(|name| count(log, name, "true") == count(log, name, "false")));
    }

    #[test]
    fn long_interval_stops_quickly_and_can_restart() {
        let engine = Engine::new(Arc::new(Fake::default()));
        let slow = MacroConfig { hours: 1, ..Default::default() };
        engine.start(Kind::Left, slow, Duration::ZERO);
        thread::sleep(Duration::from_millis(30));
        engine.stop(Kind::Left);
        engine.start(Kind::Left, limited(3), Duration::ZERO);
        wait(&engine, Kind::Left);
        assert_eq!(engine.status(Kind::Left).count, 3);
    }

    #[test]
    fn average_rate_is_close_to_target() {
        // The macro drops time in which a busy machine did not let it run at all,
        // so take the quickest of three measurements.
        let measure = || {
            let engine = Engine::new(Arc::new(Fake::default()));
            let start = Instant::now();
            engine.start(Kind::Left, MacroConfig { millis: 5, ..limited(200) }, Duration::ZERO);
            wait(&engine, Kind::Left);
            start.elapsed().as_millis()
        };
        let times = [measure(), measure(), measure()];
        let best = *times.iter().min().unwrap();
        assert!((950..1300).contains(&best), "200 repeats took {times:?} ms");
    }

    fn recording(steps: Vec<(u64, Action)>, length: u64) -> Arc<Recording> {
        let steps = steps.into_iter().map(|(ms, action)| crate::recorder::Step { at: ms * 1000, action }).collect();
        Arc::new(Recording { length: length * 1000, steps })
    }

    fn key(code: &str, down: bool) -> Action {
        Action::Key { code: code.into(), down }
    }

    fn click(down: bool) -> Action {
        Action::Button { button: Button::Left, down, x: 3, y: 4, nth: 1 }
    }

    #[test]
    fn recording_repeats_in_order_and_on_time() {
        let fake = Arc::new(Fake::default());
        let engine = Engine::new(fake.clone());
        let steps = vec![
            (0, key("KeyW", true)),
            (20, click(true)),
            (40, click(false)),
            (50, Action::Move { x: 8, y: 9 }),
            (100, key("KeyW", false)),
        ];
        let start = Instant::now();
        // At 4x speed three repeats of 400 ms take 300 ms; at normal speed 1200 ms.
        engine.play(recording(steps.clone(), 400), MacroConfig { speed: 4.0, ..limited(3) });
        wait(&engine, Kind::Record);
        let ms = start.elapsed().as_millis();
        assert!((290..900).contains(&ms), "took {ms} ms");
        assert_eq!(engine.status(Kind::Record).count, 3);
        let one = ["key 17 true", "move 3,4", "Left true 1", "move 3,4", "Left false 1", "move 8,9", "key 17 false"];
        assert_eq!(*fake.0.lock().unwrap(), one.repeat(3));

        fake.0.lock().unwrap().clear();
        engine.play(recording(steps, 10), MacroConfig { moves: false, ..limited(1) });
        wait(&engine, Kind::Record);
        assert_eq!(*fake.0.lock().unwrap(), ["key 17 true", "Left true 1", "Left false 1", "key 17 false"]);
    }

    #[test]
    fn stopping_a_recording_releases_everything() {
        let fake = Arc::new(Fake::default());
        let engine = Engine::new(fake.clone());
        let steps = vec![(0, key("KeyW", true)), (5, click(true)), (60_000, key("KeyW", false))];
        engine.play(recording(steps, 60_000), MacroConfig::default());
        until(&fake, |log| log.len() == 3);
        engine.stop_all();
        until(&fake, |log| log.len() >= 5);
        assert_eq!(
            *fake.0.lock().unwrap(),
            ["key 17 true", "move 3,4", "Left true 1", "Left false 1", "key 17 false"]
        );
    }

    /// Steps as the page sends them; opening is only noted, and fails for "Nope".
    fn task(steps: &str) -> (Arc<Fake>, Engine, MacroConfig) {
        let fake = Arc::new(Fake::default());
        let log = fake.clone();
        let open = move |target: &str, _: &dyn Fn() -> bool| {
            log.0.lock().unwrap().push(format!("open {target}"));
            if target == "Nope" { Err("not found".into()) } else { Ok(()) }
        };
        let engine = Engine { open: Arc::new(open), ..Engine::new(fake.clone()) };
        (fake, engine, MacroConfig { steps: serde_json::from_str(steps).unwrap(), ..MacroConfig::task() })
    }

    #[test]
    fn task_runs_its_steps_in_order() {
        let (fake, engine, config) = task(
            r#"[{"do":"open","target":"https://youtube.com"}, {"do":"key","keys":["ControlLeft","KeyC"],"times":2,"gap":5},
                {"do":"key","keys":[]}, {"do":"type","text":"Şu 😀\nb"}, {"do":"wait","ms":100},
                {"do":"click","button":"right","at":true,"x":7,"y":9,"times":2,"gap":20}, {"do":"click"}, {"do":"swipe","dir":"up"}]"#,
        );
        let start = Instant::now();
        engine.start_task(config, Duration::ZERO);
        wait(&engine, Kind::Task);
        assert!(start.elapsed() >= Duration::from_millis(100 + 7 * 40));
        assert_eq!((engine.status(Kind::Task).count, engine.task_step()), (1, -1));
        let log = fake.0.lock().unwrap();
        let copy = ["key 29 true", "key 46 true", "key 46 false", "key 29 false"];
        let mut expected = vec!["open https://youtube.com"];
        expected.extend(copy);
        expected.extend(copy);
        expected.extend(["text Şu 😀", "key 28 true", "key 28 false", "text b"]);
        expected.extend(["move 7,9", "Right true 1", "Right false 1", "move 7,9", "Right true 2", "Right false 2"]);
        expected.extend(["Left true 1", "Left false 1"]);
        expected.extend(["scroll Up"; 5]);
        assert_eq!(*log, expected);
    }

    #[test]
    fn task_repeats_until_its_limit() {
        let (fake, engine, config) = task(r#"[{"do":"key","keys":["KeyW"]}]"#);
        engine.start_task(MacroConfig { limit: 3, ..config }, Duration::ZERO);
        wait(&engine, Kind::Task);
        assert_eq!(engine.status(Kind::Task).count, 3);
        assert_eq!(fake.0.lock().unwrap().len(), 6);
    }

    #[test]
    fn stopping_a_task_releases_everything() {
        let (fake, engine, config) =
            task(r#"[{"do":"wait","ms":1}, {"do":"key","keys":["ShiftLeft","KeyW"],"hold":60000}, {"do":"click"}]"#);
        engine.start_task(config, Duration::ZERO);
        until(&fake, |log| log.len() == 2);
        assert_eq!(engine.task_step(), 1);
        engine.stop_all();
        until(&fake, |log| log.len() >= 4);
        assert_eq!(*fake.0.lock().unwrap(), ["key 42 true", "key 17 true", "key 17 false", "key 42 false"]);
    }

    #[test]
    fn task_stops_when_it_cannot_open_something() {
        let (fake, engine, config) = task(r#"[{"do":"open","target":"Nope"}, {"do":"click"}]"#);
        engine.start_task(MacroConfig { limit_on: false, ..config.clone() }, Duration::ZERO);
        wait(&engine, Kind::Task);
        assert_eq!(engine.task_error().as_deref(), Some("Nope"));
        assert_eq!(engine.status(Kind::Task).count, 0);
        assert_eq!(*fake.0.lock().unwrap(), ["open Nope"]);

        engine.start_task(MacroConfig { steps: config.steps[1..].to_vec(), ..config }, Duration::ZERO);
        wait(&engine, Kind::Task);
        assert_eq!(engine.task_error(), None);
    }
}
