//! Sends mouse and keyboard events to the operating system and listens to them.

use crate::keys::KeyCode;
use serde::{Deserialize, Serialize};

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod platform;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;

pub use platform::{has_permission, listen, raise_thread_priority, set_recording, System};

#[cfg(target_os = "macos")]
pub use platform::move_to_trash;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Button {
    #[default]
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    #[default]
    Up,
    Down,
    Left,
    Right,
}

pub trait Input: Send + Sync {
    fn cursor(&self) -> (i32, i32);
    fn move_to(&self, x: i32, y: i32);
    /// `nth`: which click of a double click this is (1 or 2).
    /// `at`: where the mouse was just moved to; otherwise it stays where it is.
    fn button(&self, button: Button, down: bool, nth: u8, at: Option<(i32, i32)>);
    fn key(&self, key: KeyCode, down: bool);
    /// Types a short text without line breaks, whatever the keyboard layout is.
    fn text(&self, text: &str);
    /// Turns the mouse wheel by one notch.
    fn scroll(&self, direction: Direction);
}

/// Something the user did. Events sent by this app are left out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Key { code: &'static str, down: bool },
    Button { button: Button, down: bool, x: i32, y: i32 },
    Move { x: i32, y: i32 },
}

/// A key press that may be a shortcut. Only macOS reports these; elsewhere the
/// system handles shortcuts.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct KeyPress {
    pub code: &'static str,
    /// Ctrl = 1, Alt = 2, Shift = 4, Cmd = 8.
    pub mods: u8,
    pub down: bool,
    pub repeat: bool,
    /// A top-row key pressed without fn, such as play/pause for F8.
    pub top_row: bool,
}

pub trait Listener: Send + Sync {
    /// Called only while recording is on. Must return quickly.
    fn event(&self, event: Event);
    /// Returns whether the key was used here and must not reach other apps.
    #[allow(dead_code)]
    fn key_press(&self, press: KeyPress) -> bool;
}

/// Sends events to the real desktop; CI runs it with `cargo test -- --ignored`.
#[cfg(test)]
mod tests {
    use super::*;
    use std::{thread::sleep, time::Duration};

    #[test]
    #[ignore = "moves the real mouse and presses a key"]
    fn events_reach_the_system() {
        let input = System::new();
        input.move_to(240, 180);
        sleep(Duration::from_millis(200));
        assert_eq!(input.cursor(), (240, 180));

        let key = crate::keys::lookup("F9").unwrap();
        input.key(key, true);
        sleep(Duration::from_millis(200));
        let down = platform::is_key_down(key);
        input.key(key, false);
        sleep(Duration::from_millis(200));
        assert!(down, "key does not look pressed");
        assert!(!platform::is_key_down(key), "key was not released");
    }

    #[derive(Default)]
    struct Log(std::sync::Mutex<Vec<Event>>, std::sync::Mutex<Vec<KeyPress>>);

    impl Listener for Log {
        fn event(&self, event: Event) {
            self.0.lock().unwrap().push(event);
        }
        fn key_press(&self, press: KeyPress) -> bool {
            self.1.lock().unwrap().push(press);
            press.code == "F8"
        }
    }

    #[test]
    #[ignore = "moves the real mouse and presses keys"]
    fn listener_hears_the_user_but_not_the_app() {
        let log = std::sync::Arc::new(Log::default());
        listen(log.clone());
        sleep(Duration::from_millis(500));
        set_recording(true);
        sleep(Duration::from_millis(500));

        let (app, user) = (System::new(), System::as_user());
        let press = |input: &System, code: &str| {
            for down in [true, false] {
                input.key(crate::keys::lookup(code).unwrap(), down);
                sleep(Duration::from_millis(100));
            }
        };
        user.move_to(260, 190);
        sleep(Duration::from_millis(100));
        press(&user, "ShiftLeft");
        press(&user, "F9");
        if !cfg!(target_os = "linux") {
            press(&app, "F10"); // our own events are not recorded
        }
        set_recording(false);
        sleep(Duration::from_millis(300));
        press(&user, "F9");

        let events = log.0.lock().unwrap().clone();
        let keys: Vec<_> = events.iter().filter(|e| matches!(e, Event::Key { .. })).copied().collect();
        let key = |code, down| Event::Key { code, down };
        assert_eq!(
            keys,
            [key("ShiftLeft", true), key("ShiftLeft", false), key("F9", true), key("F9", false)]
        );
        assert!(events.contains(&Event::Move { x: 260, y: 190 }), "{events:?}");

        #[cfg(target_os = "macos")]
        {
            // Do Not Disturb and play/pause are F6 and F8 without fn.
            platform::press_top_row();
            sleep(Duration::from_millis(300));
            let presses = log.1.lock().unwrap();
            for code in ["F6", "F8"] {
                assert!(presses.iter().any(|p| p.code == code && p.top_row && p.down), "{presses:?}");
            }
        }
    }
}
