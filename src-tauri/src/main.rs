#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod engine;
mod input;
mod keys;

use engine::{Engine, Kind, MacroConfig, Status, KINDS};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Settings {
    lang: String,
    on_top: bool,
    left: MacroConfig,
    right: MacroConfig,
    key: MacroConfig,
}

impl Default for Settings {
    fn default() -> Self {
        let with = |hotkey: &str| MacroConfig { hotkey: hotkey.into(), ..Default::default() };
        Self { lang: String::new(), on_top: false, left: with("F6"), right: with("F7"), key: with("F8") }
    }
}

impl Settings {
    fn of(&self, kind: Kind) -> &MacroConfig {
        match kind {
            Kind::Left => &self.left,
            Kind::Right => &self.right,
            Kind::Key => &self.key,
        }
    }
}

struct App {
    engine: Engine,
    settings: Mutex<Settings>,
    file: PathBuf,
}

impl App {
    fn start(&self, kind: Kind) {
        let config = self.settings.lock().unwrap().of(kind).clone();
        self.engine.start(kind, config);
    }

    fn toggle(&self, kind: Kind) {
        if self.engine.status(kind).running {
            self.engine.stop(kind);
        } else {
            self.start(kind);
        }
    }
}

/// Registers all shortcuts again and returns the macros that failed.
fn register_hotkeys(app: &AppHandle, settings: &Settings) -> Vec<Kind> {
    let shortcuts = app.global_shortcut();
    let _ = shortcuts.unregister_all();
    KINDS
        .into_iter()
        .filter(|&kind| {
            let Ok(shortcut) = settings.of(kind).hotkey.parse::<Shortcut>() else {
                return true;
            };
            shortcuts
                .on_shortcut(shortcut, move |app, _, event| {
                    if event.state == ShortcutState::Pressed {
                        app.state::<App>().toggle(kind);
                    }
                })
                .is_err()
        })
        .collect()
}

#[tauri::command]
fn get_settings(app: State<App>) -> Settings {
    app.settings.lock().unwrap().clone()
}

#[tauri::command]
fn save_settings(app: State<App>, window: WebviewWindow, settings: Settings) -> Result<(), String> {
    let _ = window.set_always_on_top(settings.on_top);
    let json = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    *app.settings.lock().unwrap() = settings;
    fs::write(&app.file, json).map_err(|e| e.to_string())
}

/// `false` turns the shortcuts off while a key is being picked.
#[tauri::command]
fn set_hotkeys(handle: AppHandle, app: State<App>, enabled: bool) -> Vec<Kind> {
    if enabled {
        let settings = app.settings.lock().unwrap().clone();
        register_hotkeys(&handle, &settings)
    } else {
        let _ = handle.global_shortcut().unregister_all();
        vec![]
    }
}

#[tauri::command]
fn start(app: State<App>, kind: Kind) {
    app.start(kind);
}

#[tauri::command]
fn stop(app: State<App>, kind: Kind) {
    app.engine.stop(kind);
}

#[tauri::command]
fn status(app: State<App>) -> [Status; 3] {
    KINDS.map(|k| app.engine.status(k))
}

#[tauri::command]
fn cursor(app: State<App>) -> (i32, i32) {
    app.engine.cursor()
}

#[tauri::command]
fn has_permission(ask: bool) -> bool {
    input::has_permission(ask)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let dir = app.path().app_config_dir()?;
            fs::create_dir_all(&dir)?;
            let file = dir.join("settings.json");
            let settings: Settings = fs::read_to_string(&file)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_always_on_top(settings.on_top);
            }
            app.manage(App {
                engine: Engine::new(Arc::new(input::System::new())),
                settings: Mutex::new(settings),
                file,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            set_hotkeys,
            start,
            stop,
            status,
            cursor,
            has_permission
        ])
        .build(tauri::generate_context!())
        .expect("failed to start the app")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                app.state::<App>().engine.stop_all();
                // Wait for the last release event so no key stays pressed.
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
        });
}
