//! X11 (XTEST) support, for development and tests only.

use super::{Button, Input};
use crate::keys::KeyCode;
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

    fn fake(&self, kind: u8, detail: u8) {
        let _ = self.conn.xtest_fake_input(kind, detail, 0, self.root, 0, 0, 0);
        let _ = self.conn.flush();
    }
}

fn keycode(key: KeyCode) -> u8 {
    let evdev = match key.scan {
        0xE01C => 96,
        0xE035 => 98,
        0xE047 => 102,
        0xE048 => 103,
        0xE049 => 104,
        0xE04B => 105,
        0xE04D => 106,
        0xE04F => 107,
        0xE050 => 108,
        0xE051 => 109,
        0xE053 => 111,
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

    fn button(&self, button: Button, down: bool, _nth: u8) {
        let kind = if down { BUTTON_PRESS_EVENT } else { BUTTON_RELEASE_EVENT };
        self.fake(kind, if button == Button::Left { 1 } else { 3 });
    }

    fn key(&self, key: KeyCode, down: bool) {
        self.fake(if down { KEY_PRESS_EVENT } else { KEY_RELEASE_EVENT }, keycode(key));
    }
}
