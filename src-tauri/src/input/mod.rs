//! Sends mouse and keyboard events to the operating system.

use crate::keys::KeyCode;

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod platform;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;

pub use platform::{has_permission, raise_thread_priority, System};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    Left,
    Right,
}

pub trait Input: Send + Sync {
    fn cursor(&self) -> (i32, i32);
    fn move_to(&self, x: i32, y: i32);
    /// `nth`: which click of a double click this is (1 or 2).
    fn button(&self, button: Button, down: bool, nth: u8);
    fn key(&self, key: KeyCode, down: bool);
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
}
