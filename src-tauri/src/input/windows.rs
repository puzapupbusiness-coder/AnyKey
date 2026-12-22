use super::{Button, Input};
use crate::keys::KeyCode;
use windows_sys::Win32::{
    Foundation::POINT,
    UI::{
        Input::KeyboardAndMouse::*,
        WindowsAndMessaging::{GetCursorPos, GetSystemMetrics, SetCursorPos, SM_SWAPBUTTON},
    },
};

pub fn raise_thread_priority() {}

pub fn has_permission(_ask: bool) -> bool {
    true
}

#[cfg(test)]
pub fn is_key_down(key: KeyCode) -> bool {
    unsafe {
        let vk = MapVirtualKeyW(key.scan.into(), MAPVK_VSC_TO_VK_EX);
        GetAsyncKeyState(vk as i32) < 0
    }
}

pub struct System;

impl System {
    pub fn new() -> Self {
        Self
    }
}

fn send(input: INPUT) {
    unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) };
}

impl Input for System {
    fn cursor(&self) -> (i32, i32) {
        let mut p = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut p) };
        (p.x, p.y)
    }

    fn move_to(&self, x: i32, y: i32) {
        unsafe { SetCursorPos(x, y) };
    }

    fn button(&self, button: Button, down: bool, _nth: u8) {
        // Undo swapped mouse buttons (left-handed setting).
        let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
        let flags = match (button == Button::Left) != swapped {
            true if down => MOUSEEVENTF_LEFTDOWN,
            true => MOUSEEVENTF_LEFTUP,
            false if down => MOUSEEVENTF_RIGHTDOWN,
            false => MOUSEEVENTF_RIGHTUP,
        };
        send(INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 },
            },
        });
    }

    fn key(&self, key: KeyCode, down: bool) {
        // Scan codes also reach games; the keyboard layout decides the letter.
        let mut flags = KEYEVENTF_SCANCODE;
        if key.scan > 0xFF {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if !down {
            flags |= KEYEVENTF_KEYUP;
        }
        send(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT { wVk: 0, wScan: key.scan & 0xFF, dwFlags: flags, time: 0, dwExtraInfo: 0 },
            },
        });
    }
}
