//! X11 (XTEST) support, for development and tests only.

use super::{Button, Direction, Event, Input, Listener};
use crate::keys::{self, KeyCode};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        Arc, OnceLock,
    },
    thread,
    time::Duration,
};
use x11rb::{
    connection::Connection,
    protocol::{
        xproto::{
            ConnectionExt as _, BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, KEY_PRESS_EVENT,
            KEY_RELEASE_EVENT,
        },
        xtest::ConnectionExt as _,
    },
    rust_connection::RustConnection,
};

pub fn has_permission(_ask: bool) -> bool {
    true
}

pub fn raise_thread_priority() {}

static LISTENER: OnceLock<Arc<dyn Listener>> = OnceLock::new();
static RECORDING: AtomicBool = AtomicBool::new(false);

pub fn listen(listener: Arc<dyn Listener>) {
    let _ = LISTENER.set(listener);
}

pub fn set_recording(on: bool) {
    if !RECORDING.swap(on, SeqCst) && on {
        thread::spawn(poll);
    }
}

/// Compares the state of the keyboard and mouse a few hundred times per second.
fn poll() {
    let (Some(listener), sys) = (LISTENER.get(), System::new()) else { return };
    let state = || {
        let keys = sys.conn.query_keymap().ok()?.reply().ok()?.keys;
        let p = sys.conn.query_pointer(sys.root).ok()?.reply().ok()?;
        Some((keys, i32::from(p.root_x), i32::from(p.root_y), u16::from(p.mask)))
    };
    let Some(mut old) = state() else { return };
    while RECORDING.load(SeqCst) {
        thread::sleep(Duration::from_millis(3));
        let Some(new) = state() else { return };
        let (x, y) = (new.1, new.2);
        if (x, y) != (old.1, old.2) {
            listener.event(Event::Move { x, y });
        }
        for (button, bit) in [(Button::Left, 1 << 8), (Button::Right, 1 << 10)] {
            if (new.3 ^ old.3) & bit != 0 {
                listener.event(Event::Button { button, down: new.3 & bit != 0, x, y });
            }
        }
        for code in 8..=255usize {
            let bit = |keys: &[u8; 32]| keys[code / 8] & (1 << (code % 8)) != 0;
            if bit(&new.0) != bit(&old.0) {
                if let Some(name) = keys::find(|k| usize::from(keycode(k)) == code) {
                    listener.event(Event::Key { code: name, down: bit(&new.0) });
                }
            }
        }
        old = new;
    }
}

pub struct System {
    conn: RustConnection,
    root: u32,
}

impl System {
    pub fn new() -> Self {
        let (conn, screen) = x11rb::connect(None).expect("could not connect to X11");
        let root = conn.setup().roots[screen].root;
        Self { conn, root }
    }

    #[cfg(test)]
    pub fn as_user() -> Self {
        Self::new()
    }

    fn fake(&self, kind: u8, detail: u8) {
        let _ = self.conn.xtest_fake_input(kind, detail, 0, self.root, 0, 0, 0);
        let _ = self.conn.flush();
    }
}

fn keycode(key: KeyCode) -> u8 {
    let evdev = match key.scan {
        0xE01C => 96,
        0xE01D => 97,
        0xE035 => 98,
        0xE038 => 100,
        0xE047 => 102,
        0xE048 => 103,
        0xE049 => 104,
        0xE04B => 105,
        0xE04D => 106,
        0xE04F => 107,
        0xE050 => 108,
        0xE051 => 109,
        0xE053 => 111,
        0xE05B => 125,
        0xE05C => 126,
        other => other as u8,
    };
    evdev + 8
}

#[cfg(test)]
pub fn is_key_down(key: KeyCode) -> bool {
    let sys = System::new();
    let keys = sys.conn.query_keymap().unwrap().reply().unwrap().keys;
    let code = keycode(key);
    keys[code as usize / 8] & (1 << (code % 8)) != 0
}

impl Input for System {
    fn cursor(&self) -> (i32, i32) {
        self.conn
            .query_pointer(self.root)
            .ok()
            .and_then(|c| c.reply().ok())
            .map_or((0, 0), |p| (p.root_x.into(), p.root_y.into()))
    }

    fn move_to(&self, x: i32, y: i32) {
        let _ = self.conn.warp_pointer(x11rb::NONE, self.root, 0, 0, 0, 0, x as i16, y as i16);
        let _ = self.conn.flush();
    }

    fn button(&self, button: Button, down: bool, _nth: u8, _at: Option<(i32, i32)>) {
        let kind = if down { BUTTON_PRESS_EVENT } else { BUTTON_RELEASE_EVENT };
        self.fake(kind, if button == Button::Left { 1 } else { 3 });
    }

    fn key(&self, key: KeyCode, down: bool) {
        self.fake(if down { KEY_PRESS_EVENT } else { KEY_RELEASE_EVENT }, keycode(key));
    }

    /// Letters, digits and spaces of a US keyboard are enough for development.
    fn text(&self, text: &str) {
        let shift = keys::lookup("ShiftLeft").unwrap();
        for c in text.chars() {
            let code = match c {
                ' ' => "Space".into(),
                '0'..='9' => format!("Digit{c}"),
                _ => format!("Key{}", c.to_ascii_uppercase()),
            };
            let Some(key) = keys::lookup(&code) else { continue };
            if c.is_ascii_uppercase() {
                self.key(shift, true);
            }
            self.key(key, true);
            self.key(key, false);
            if c.is_ascii_uppercase() {
                self.key(shift, false);
            }
        }
    }

    fn scroll(&self, direction: Direction) {
        let button = match direction {
            Direction::Up => 4,
            Direction::Down => 5,
            Direction::Left => 6,
            Direction::Right => 7,
        };
        self.fake(BUTTON_PRESS_EVENT, button);
        self.fake(BUTTON_RELEASE_EVENT, button);
    }
}
