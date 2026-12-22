use super::{Button, Direction, Event, Input, Listener};
use crate::keys::{self, KeyCode};
use std::{
    ptr::null_mut,
    sync::{mpsc, Arc, Mutex, OnceLock},
    thread,
};
use windows_sys::Win32::{
    Foundation::{LPARAM, LRESULT, POINT, WPARAM},
    System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

/// Marks the events this app sends, so recordings can leave them out.
const OWN_EVENT: usize = 0x414E_594B;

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

static LISTENER: OnceLock<Arc<dyn Listener>> = OnceLock::new();
/// The thread that holds the hooks while recording.
static HOOK_THREAD: Mutex<Option<u32>> = Mutex::new(None);

pub fn listen(listener: Arc<dyn Listener>) {
    let _ = LISTENER.set(listener);
}

pub fn set_recording(on: bool) {
    let mut hook = HOOK_THREAD.lock().unwrap();
    if !on {
        if let Some(id) = hook.take() {
            unsafe { PostThreadMessageW(id, WM_QUIT, 0, 0) };
        }
    } else if hook.is_none() {
        let (send, receive) = mpsc::channel();
        thread::spawn(move || unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            let keyboard = SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), module, 0);
            let mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), module, 0);
            let mut msg = std::mem::zeroed();
            // Creates the message queue, so that WM_QUIT cannot get lost.
            PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
            let _ = send.send(GetCurrentThreadId());
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {}
            UnhookWindowsHookEx(keyboard);
            UnhookWindowsHookEx(mouse);
        });
        *hook = receive.recv().ok();
    }
}

fn tell(event: Event) {
    if let Some(listener) = LISTENER.get() {
        listener.event(event);
    }
}

unsafe extern "system" fn on_key(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    let key = &*(data as *const KBDLLHOOKSTRUCT);
    if code == HC_ACTION as i32 && key.dwExtraInfo != OWN_EVENT {
        let mut scan = key.scanCode as u16 & 0xFF;
        // Windows reports the right Shift key as extended, but its scan code is not.
        if key.flags & LLKHF_EXTENDED != 0 && scan != 0x36 {
            scan |= 0xE000;
        }
        let down = matches!(message as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        if let Some(code) = keys::find(|k| k.scan == scan) {
            tell(Event::Key { code, down });
        }
    }
    CallNextHookEx(null_mut(), code, message, data)
}

unsafe extern "system" fn on_mouse(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    let mouse = &*(data as *const MSLLHOOKSTRUCT);
    if code == HC_ACTION as i32 && mouse.dwExtraInfo != OWN_EVENT {
        let (x, y) = (mouse.pt.x, mouse.pt.y);
        let button = |button, down| tell(Event::Button { button, down, x, y });
        match message as u32 {
            WM_MOUSEMOVE => tell(Event::Move { x, y }),
            WM_LBUTTONDOWN => button(Button::Left, true),
            WM_LBUTTONUP => button(Button::Left, false),
            WM_RBUTTONDOWN => button(Button::Right, true),
            WM_RBUTTONUP => button(Button::Right, false),
            _ => {}
        }
    }
    CallNextHookEx(null_mut(), code, message, data)
}

pub struct System {
    mark: usize,
}

impl System {
    pub fn new() -> Self {
        Self { mark: OWN_EVENT }
    }

    /// Sends events that look like the user's own.
    #[cfg(test)]
    pub fn as_user() -> Self {
        Self { mark: 0 }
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
        // Works in games too, and marks the event as ours unlike SetCursorPos.
        // The extra half pixel keeps Windows from rounding down to the pixel before.
        let axis = |v: i32, origin: i32, size: i32| {
            ((i64::from(v - origin) * 65536 + 32768) / i64::from(size.max(1))) as i32
        };
        let (dx, dy) = unsafe {
            (
                axis(x, GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN)),
                axis(y, GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN)),
            )
        };
        let flags = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
        send(INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT { dx, dy, mouseData: 0, dwFlags: flags, time: 0, dwExtraInfo: self.mark },
            },
        });
    }

    fn button(&self, button: Button, down: bool, _nth: u8, _at: Option<(i32, i32)>) {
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
                mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: flags, time: 0, dwExtraInfo: self.mark },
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
                ki: KEYBDINPUT { wVk: 0, wScan: key.scan & 0xFF, dwFlags: flags, time: 0, dwExtraInfo: self.mark },
            },
        });
    }

    fn text(&self, text: &str) {
        for unit in text.encode_utf16() {
            for flags in [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP] {
                send(INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT { wVk: 0, wScan: unit, dwFlags: flags, time: 0, dwExtraInfo: self.mark },
                    },
                });
            }
        }
    }

    fn scroll(&self, direction: Direction) {
        let (flags, turn) = match direction {
            Direction::Up => (MOUSEEVENTF_WHEEL, 120),
            Direction::Down => (MOUSEEVENTF_WHEEL, -120),
            Direction::Left => (MOUSEEVENTF_HWHEEL, -120),
            Direction::Right => (MOUSEEVENTF_HWHEEL, 120),
        };
        send(INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: turn as _, dwFlags: flags, time: 0, dwExtraInfo: self.mark },
            },
        });
    }
}
