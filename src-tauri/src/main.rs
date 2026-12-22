#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod dots;
mod engine;
mod input;
mod keys;
mod open;
mod recorder;
mod task;
mod update;

use engine::{Engine, Kind, MacroConfig, Status, KINDS};
use recorder::{End, Recorder, Recording};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        Arc, Mutex,
    },
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow, WindowEvent};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Settings {
    lang: String,
    on_top: bool,
    left: MacroConfig,
    right: MacroConfig,
    key: MacroConfig,
    record: MacroConfig,
    task: MacroConfig,
    /// All tasks the user saved. The page copies the chosen one to `task`.
    tasks: Vec<SavedTask>,
    task_index: usize,
    /// Starts and stops recording; `record.hotkey` plays it.
    record_hotkey: String,
    /// Download new versions without asking. Installing always waits for the user.
    auto_update: bool,
    /// The version that ran last, to notice an update.
    version: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct SavedTask {
    /// Empty until the user names it.
    name: String,
    prompt: String,
    steps: Vec<task::Step>,
    limit_on: bool,
    limit: u32,
}

impl Default for SavedTask {
    fn default() -> Self {
        let MacroConfig { prompt, steps, limit_on, limit, .. } = MacroConfig::task();
        Self { name: String::new(), prompt, steps, limit_on, limit }
    }
}

impl Default for Settings {
    fn default() -> Self {
        let with = |hotkey: &str| MacroConfig { hotkey: hotkey.into(), ..Default::default() };
        Self {
            lang: String::new(),
            on_top: false,
            left: with("F6"),
            right: with("F7"),
            key: with("F8"),
            record: with("F9"),
            task: MacroConfig::task(),
            tasks: vec![],
            task_index: 0,
            record_hotkey: "F10".into(),
            auto_update: true,
            version: String::new(),
        }
    }
}

impl Settings {
    fn of(&self, kind: Kind) -> &MacroConfig {
        match kind {
            Kind::Left => &self.left,
            Kind::Right => &self.right,
            Kind::Key => &self.key,
            Kind::Record => &self.record,
            Kind::Task => &self.task,
        }
    }

    fn target(&mut self, kind: Kind) -> &mut MacroConfig {
        if kind == Kind::Right { &mut self.right } else { &mut self.left }
    }

    fn shortcuts(&self) -> Vec<(String, Shortcut)> {
        KINDS
            .map(|k| (self.of(k).hotkey.clone(), Shortcut::Toggle(k)))
            .into_iter()
            .chain([(self.record_hotkey.clone(), Shortcut::Record)])
            .collect()
    }

    /// Tasks came with 1.2.0. If the user already uses their shortcut for something else, take a free one.
    fn free_task_shortcut(&mut self) {
        let used = [&self.left, &self.right, &self.key, &self.record].map(|c| &c.hotkey);
        let free = |key: &&str| !used.iter().any(|u| u == key) && self.record_hotkey != *key && self.key.key_code != *key;
        let own = self.task.hotkey.clone();
        if !free(&own.as_str()) {
            if let Some(key) = ["F4", "F3", "F5", "F11", "F12", "F2", "F1"].iter().find(|k| free(k)) {
                self.task.hotkey = key.to_string();
            }
        }
    }
}

/// What a shortcut does.
#[derive(Clone, Copy)]
enum Shortcut {
    Toggle(Kind),
    Record,
}

struct App {
    engine: Engine,
    settings: Mutex<Settings>,
    recorder: Mutex<Option<Recorder>>,
    recording: Mutex<Arc<Recording>>,
    /// The user is dragging a target; other window moves are ours.
    dragging: AtomicBool,
    /// Targets let clicks through while a macro runs.
    dots_locked: AtomicBool,
    dir: PathBuf,
    update: Mutex<UpdateState>,
    /// What the last search found; only these can be deleted.
    old_copies: Mutex<Vec<update::OldCopy>>,
}

#[derive(Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Stage {
    #[default]
    Idle,
    Checking,
    Latest,
    Available,
    Downloading,
    Ready,
    Failed,
}

#[derive(Default)]
struct UpdateState {
    stage: Stage,
    found: Option<update::Update>,
    file: Option<PathBuf>,
}

impl App {
    fn start(&self, handle: &AppHandle, kind: Kind) {
        if self.recorder.lock().unwrap().is_some() {
            return;
        }
        let config = self.settings.lock().unwrap().of(kind).clone();
        if kind == Kind::Record {
            self.engine.play(self.recording.lock().unwrap().clone(), config);
        } else if kind == Kind::Task {
            self.engine.start_task(config, Duration::from_millis(60)); // targets must not catch clicks
        } else {
            // Give the target a moment to let clicks through.
            let delay = if config.fixed_on && kind != Kind::Key { 60 } else { 0 };
            self.engine.start(kind, config, Duration::from_millis(delay));
        }
        self.lock_dots(handle, true);
    }

    fn lock_dots(&self, handle: &AppHandle, locked: bool) {
        if self.dots_locked.swap(locked, SeqCst) != locked {
            for kind in [Kind::Left, Kind::Right] {
                let window = dots::window(handle, kind);
                if let Some(window) = window.filter(|w| w.is_visible().unwrap_or(false)) {
                    let _ = window.set_ignore_cursor_events(locked);
                }
            }
        }
    }

    fn show_dots(&self, handle: &AppHandle) {
        let mut settings = self.settings.lock().unwrap().clone();
        for kind in [Kind::Left, Kind::Right] {
            let Some(window) = dots::window(handle, kind) else { continue };
            let config = settings.target(kind);
            let shown = window.is_visible().unwrap_or(false);
            if config.fixed_on && !shown {
                self.dragging.store(false, SeqCst);
                dots::place(&window, (config.x, config.y));
                let _ = window.show();
                let _ = window.set_ignore_cursor_events(self.dots_locked.load(SeqCst));
            } else if !config.fixed_on && shown {
                let _ = window.hide();
            }
        }
    }

    fn start_recording(&self) {
        let mut recorder = self.recorder.lock().unwrap();
        if recorder.is_some() {
            return;
        }
        self.engine.stop_all();
        let shortcuts = self.settings.lock().unwrap().shortcuts();
        // Shortcuts without modifiers are single keys that never belong to the recording.
        let ignore = shortcuts.into_iter().map(|s| s.0).filter(|s| !s.contains('+')).collect();
        *recorder = Some(Recorder::new(ignore));
        drop(recorder);
        input::set_recording(true);
    }

    fn stop_recording(&self, end: End) {
        let Some(recorder) = self.recorder.lock().unwrap().take() else { return };
        input::set_recording(false);
        let recording = recorder.finish(end);
        // An empty recording is a mistake; keep the last one.
        if recording.presses() > 0 {
            self.keep(recording);
        }
    }

    fn keep(&self, recording: Recording) {
        if let Ok(json) = serde_json::to_string(&recording) {
            let _ = fs::write(self.dir.join("recording.json"), json);
        }
        *self.recording.lock().unwrap() = Arc::new(recording);
    }

    fn run(&self, handle: &AppHandle, shortcut: Shortcut) {
        match shortcut {
            Shortcut::Toggle(kind) if self.engine.status(kind).running => self.engine.stop(kind),
            Shortcut::Toggle(kind) => self.start(handle, kind),
            Shortcut::Record if self.recorder.lock().unwrap().is_none() => self.start_recording(),
            Shortcut::Record => {
                let with_modifiers = self.settings.lock().unwrap().record_hotkey.contains('+');
                self.stop_recording(End::Shortcut { with_modifiers });
            }
        }
    }
}

struct Listener(AppHandle);

#[cfg(target_os = "macos")]
type Keys = shortcuts::Taps;

impl input::Listener for Listener {
    fn event(&self, event: input::Event) {
        if let Some(recorder) = self.0.state::<App>().recorder.lock().unwrap().as_mut() {
            recorder.push(event);
        }
    }

    #[cfg(target_os = "macos")]
    fn key_press(&self, press: input::KeyPress) -> bool {
        self.0.state::<Keys>().key_press(&self.0, press)
    }

    #[cfg(not(target_os = "macos"))]
    fn key_press(&self, _: input::KeyPress) -> bool {
        false
    }
}

/// Shortcuts on macOS: any single key works, and the top row works without fn.
#[cfg(target_os = "macos")]
mod shortcuts {
    use super::*;

    #[derive(Default)]
    pub struct Taps {
        /// `None` while a key is being picked.
        active: Mutex<Option<Vec<(u8, String, Shortcut)>>>,
        /// Keys whose release must not reach other apps either.
        swallowed: Mutex<Vec<&'static str>>,
    }

    fn parse(hotkey: &str) -> (u8, String) {
        let mut mods = 0;
        let mut code = String::new();
        for part in hotkey.split('+') {
            match part {
                "Ctrl" => mods |= 1,
                "Alt" => mods |= 2,
                "Shift" => mods |= 4,
                "Super" => mods |= 8,
                key => code = key.into(),
            }
        }
        (mods, code)
    }

    impl Taps {
        pub fn key_press(&self, app: &AppHandle, press: input::KeyPress) -> bool {
            let mut swallowed = self.swallowed.lock().unwrap();
            let known = swallowed.iter().position(|&c| c == press.code);
            if !press.down {
                return known.map(|i| swallowed.remove(i)).is_some();
            }
            if known.is_some() && press.repeat {
                return true;
            }
            let shortcut = {
                let active = self.active.lock().unwrap();
                let Some(active) = &*active else {
                    // The window cannot see top-row keys, so pass them on.
                    if press.top_row {
                        let _ = app.emit_to("main", "top-row", press.code);
                        swallowed.push(press.code);
                    }
                    return press.top_row;
                };
                active.iter().find(|s| s.0 == press.mods && s.1 == press.code).map(|s| s.2)
            };
            let Some(shortcut) = shortcut else { return false };
            if known.is_none() {
                swallowed.push(press.code);
            }
            drop(swallowed);
            if !press.repeat {
                app.state::<App>().run(app, shortcut);
            }
            true
        }
    }

    pub fn register(app: &AppHandle, settings: &Settings) -> Vec<String> {
        let list = settings.shortcuts().into_iter().map(|(hotkey, shortcut)| {
            let (mods, code) = parse(&hotkey);
            (mods, code, shortcut)
        });
        *app.state::<Taps>().active.lock().unwrap() = Some(list.collect());
        vec![]
    }

    pub fn unregister(app: &AppHandle) {
        *app.state::<Taps>().active.lock().unwrap() = None;
    }
}

#[cfg(not(target_os = "macos"))]
mod shortcuts {
    use super::*;
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

    /// Registers all shortcuts again and returns those that failed.
    pub fn register(app: &AppHandle, settings: &Settings) -> Vec<String> {
        unregister(app);
        let mut failed = vec![];
        for (hotkey, action) in settings.shortcuts() {
            let result = app.global_shortcut().on_shortcut(hotkey.as_str(), move |app, _, event| {
                if event.state == ShortcutState::Pressed {
                    app.state::<App>().run(app, action);
                }
            });
            if result.is_err() {
                failed.push(hotkey);
            }
        }
        failed
    }

    pub fn unregister(app: &AppHandle) {
        let _ = app.global_shortcut().unregister_all();
    }
}

#[tauri::command]
fn get_settings(app: State<App>) -> Settings {
    app.settings.lock().unwrap().clone()
}

#[tauri::command]
fn save_settings(handle: AppHandle, app: State<App>, window: WebviewWindow, settings: Settings) -> Result<(), String> {
    let _ = window.set_always_on_top(settings.on_top);
    let json = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    *app.settings.lock().unwrap() = settings;
    app.show_dots(&handle);
    fs::write(app.dir.join("settings.json"), json).map_err(|e| e.to_string())
}

/// `false` turns the shortcuts off while a key is being picked.
#[tauri::command]
fn set_hotkeys(handle: AppHandle, app: State<App>, enabled: bool) -> Vec<String> {
    if enabled {
        let settings = app.settings.lock().unwrap().clone();
        shortcuts::register(&handle, &settings)
    } else {
        shortcuts::unregister(&handle);
        vec![]
    }
}

#[tauri::command]
fn start(handle: AppHandle, app: State<App>, kind: Kind) {
    app.start(&handle, kind);
}

#[tauri::command]
fn stop(app: State<App>, kind: Kind) {
    app.engine.stop(kind);
}

/// Records from the button in the window.
#[tauri::command]
fn record(app: State<App>, on: bool) {
    if on {
        app.start_recording();
    } else {
        app.stop_recording(End::Click);
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FullStatus {
    macros: [Status; KINDS.len()],
    recording: bool,
    /// Length and number of presses of the recording, live while recording.
    length: u64,
    presses: usize,
    /// The step that runs now, or -1.
    task_step: i64,
    /// What the last task could not open.
    task_error: Option<String>,
}

#[tauri::command]
fn status(handle: AppHandle, app: State<App>) -> FullStatus {
    if !app.engine.any_running() {
        app.lock_dots(&handle, false);
    }
    let live = app.recorder.lock().unwrap().as_ref().map(|r| (r.elapsed().as_millis() as u64, r.presses()));
    let (length, presses) = live.unwrap_or_else(|| {
        let saved = app.recording.lock().unwrap();
        (saved.length / 1000, saved.presses())
    });
    FullStatus {
        macros: KINDS.map(|k| app.engine.status(k)),
        recording: live.is_some(),
        length,
        presses,
        task_step: app.engine.task_step(),
        task_error: app.engine.task_error(),
    }
}

#[tauri::command]
fn cursor(app: State<App>) -> (i32, i32) {
    app.engine.cursor()
}

/// Moves the target. Without a point it goes next to the window.
#[tauri::command]
fn place_dot(handle: AppHandle, app: State<App>, kind: Kind, at: Option<(i32, i32)>) -> (i32, i32) {
    let at = at.unwrap_or_else(|| dots::default_spot(&handle, kind));
    app.dragging.store(false, SeqCst);
    if let Some(window) = dots::window(&handle, kind) {
        dots::place(&window, at);
    }
    at
}

/// Called by the target itself when the user presses it.
#[tauri::command]
fn drag_dot(app: State<App>, window: WebviewWindow) {
    if !app.engine.any_running() {
        app.dragging.store(true, SeqCst);
        let _ = window.start_dragging();
    }
}

#[tauri::command]
fn has_permission(ask: bool) -> bool {
    input::has_permission(ask)
}

#[derive(Serialize)]
struct UpdateInfo {
    current: &'static str,
    stage: Stage,
    version: Option<String>,
    notes: Option<String>,
}

#[tauri::command]
fn update_info(app: State<App>) -> UpdateInfo {
    let update = app.update.lock().unwrap();
    let version = update.found.as_ref().map(|u| u.version.clone());
    let notes = update.found.as_ref().map(|u| u.notes.clone());
    UpdateInfo { current: update::VERSION, stage: update.stage, version, notes }
}

/// Looks for a new version and, with `download`, also gets it. Runs in the background.
#[tauri::command]
fn update_check(handle: AppHandle, app: State<App>, download: bool) {
    let mut update = app.update.lock().unwrap();
    let known = update.found.clone().filter(|_| update.stage != Stage::Failed);
    match update.stage {
        Stage::Checking | Stage::Downloading | Stage::Ready => return,
        Stage::Available if !download => return,
        _ => update.stage = if known.is_some() { Stage::Downloading } else { Stage::Checking },
    }
    drop(update);
    std::thread::spawn(move || {
        let app = handle.state::<App>();
        let set = |stage, found, file| *app.update.lock().unwrap() = UpdateState { stage, found, file };
        let found = match known.map_or_else(update::check, |u| Ok(Some(u))) {
            Ok(Some(found)) => found,
            Ok(None) => return set(Stage::Latest, None, None),
            Err(error) => {
                eprintln!("update check failed: {error}");
                return set(Stage::Failed, None, None);
            }
        };
        if !download {
            return set(Stage::Available, Some(found), None);
        }
        set(Stage::Downloading, Some(found.clone()), None);
        match update::download(&found, &app.dir.join("update")) {
            Ok(file) => set(Stage::Ready, Some(found), Some(file)),
            Err(error) => {
                eprintln!("update download failed: {error}");
                set(Stage::Failed, None, None);
            }
        }
    });
}

/// Installs the downloaded version and starts it.
#[tauri::command(async)]
fn update_install(handle: AppHandle, app: State<App>) -> Result<(), String> {
    let (file, version) = {
        let update = app.update.lock().unwrap();
        let (Some(file), Some(found)) = (&update.file, &update.found) else { return Ok(()) };
        (file.clone(), found.version.clone())
    };
    app.engine.stop_all();
    if update::install(&file, &version)? {
        handle.exit(0);
    }
    Ok(())
}

#[tauri::command(async)]
fn find_old_copies(handle: AppHandle, app: State<App>) -> Vec<update::OldCopy> {
    let path = handle.path();
    let mut folders = vec![];
    if cfg!(target_os = "macos") {
        folders.push("/Applications".into());
        folders.extend(path.home_dir().map(|h| h.join("Applications")));
    }
    folders.extend(path.download_dir());
    folders.extend(path.desktop_dir());
    let found = update::old_copies(&folders);
    *app.old_copies.lock().unwrap() = found.clone();
    found
}

/// Moves one of the copies found last to the Trash.
#[tauri::command(async)]
fn delete_old_copy(app: State<App>, path: PathBuf) -> Result<(), String> {
    let mut copies = app.old_copies.lock().unwrap();
    let index = copies.iter().position(|c| c.path == path).ok_or("not in the list")?;
    update::trash(&path)?;
    copies.remove(index);
    Ok(())
}

fn dot_moved(handle: &AppHandle, kind: Kind) {
    let app = handle.state::<App>();
    if !app.dragging.load(SeqCst) {
        return;
    }
    if let Some((x, y)) = dots::window(handle, kind).as_ref().and_then(dots::center) {
        {
            let mut settings = app.settings.lock().unwrap();
            let config = settings.target(kind);
            (config.x, config.y) = (x, y);
        }
        let _ = handle.emit_to("main", "dot-moved", (kind, x, y));
    }
}

fn load<T: serde::de::DeserializeOwned + Default>(file: PathBuf) -> T {
    fs::read_to_string(file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn main() {
    let builder = tauri::Builder::default();
    #[cfg(not(target_os = "macos"))]
    let builder = builder.plugin(tauri_plugin_global_shortcut::Builder::new().build());
    #[cfg(target_os = "macos")]
    let builder = builder.manage(Keys::default());
    builder
        .setup(|app| {
            let dir = app.path().app_config_dir()?;
            fs::create_dir_all(&dir)?;
            let mut settings: Settings = load(dir.join("settings.json"));
            settings.free_task_shortcut();
            let updated = settings.version != update::VERSION;
            update::after_start(updated);
            if updated {
                settings.version = update::VERSION.into();
                if let Ok(json) = serde_json::to_string_pretty(&settings) {
                    let _ = fs::write(dir.join("settings.json"), json);
                }
                let _ = fs::remove_dir_all(dir.join("update"));
            }
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_always_on_top(settings.on_top);
            }
            app.manage(App {
                engine: Engine::new(Arc::new(input::System::new())),
                settings: Mutex::new(settings),
                recorder: Mutex::default(),
                recording: Mutex::new(Arc::new(load(dir.join("recording.json")))),
                dragging: AtomicBool::new(false),
                dots_locked: AtomicBool::new(false),
                dir,
                update: Mutex::default(),
                old_copies: Mutex::default(),
            });
            let handle = app.handle();
            dots::create(handle)?;
            handle.state::<App>().show_dots(handle);
            input::listen(Arc::new(Listener(handle.clone())));
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::Moved(_) => {
                if let Some(kind) = dots::kind(window.label()) {
                    dot_moved(window.app_handle(), kind);
                }
            }
            // The target windows would keep the app open.
            WindowEvent::Destroyed if window.label() == "main" => window.app_handle().exit(0),
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            set_hotkeys,
            start,
            stop,
            record,
            status,
            cursor,
            place_dot,
            drag_dot,
            has_permission,
            update_info,
            update_check,
            update_install,
            find_old_copies,
            delete_old_copy
        ])
        .build(tauri::generate_context!())
        .expect("failed to start the app")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                app.state::<App>().engine.stop_all();
                // Wait for the last release event so no key stays pressed.
                std::thread::sleep(Duration::from_millis(40));
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_from_before_tasks_load() {
        let mut old = serde_json::to_value(Settings::default()).unwrap();
        for name in ["task", "tasks", "taskIndex"] {
            old.as_object_mut().unwrap().remove(name);
        }
        old["left"].as_object_mut().unwrap().remove("steps");
        old["left"].as_object_mut().unwrap().remove("prompt");
        old["left"]["millis"] = 7.into();
        let mut settings: Settings = serde_json::from_value(old).unwrap();
        assert_eq!(settings.left.millis, 7);
        assert_eq!(settings.task, MacroConfig::task());
        assert_eq!((settings.task.hotkey.as_str(), settings.task.limit_on, settings.task.limit), ("F4", true, 1));

        settings.free_task_shortcut();
        assert_eq!(settings.task.hotkey, "F4");
        settings.right.hotkey = "F4".into();
        settings.free_task_shortcut();
        assert_eq!(settings.task.hotkey, "F3");
    }

    #[test]
    fn saved_tasks_survive() {
        let mut json = serde_json::to_value(Settings::default()).unwrap();
        json["taskIndex"] = 1.into();
        json["tasks"] = serde_json::json!([
            { "name": "Farm", "prompt": "press W", "steps": [{ "do": "wait", "ms": 5 }], "limitOn": false, "limit": 3 },
            {},
        ]);
        let settings: Settings = serde_json::from_value(json).unwrap();
        assert_eq!(settings.tasks[1], SavedTask::default());
        let saved = serde_json::to_value(&settings).unwrap();
        assert_eq!((&saved["tasks"][0]["name"], &saved["taskIndex"]), (&"Farm".into(), &1.into()));
        assert_eq!(saved["tasks"][0]["steps"][0]["ms"], 5);
        assert_eq!((&saved["tasks"][0]["limitOn"], &saved["tasks"][1]["limitOn"]), (&false.into(), &true.into()));
    }
}
