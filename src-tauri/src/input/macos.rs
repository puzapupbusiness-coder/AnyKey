use super::{Button, Direction, Event, Input, KeyPress, Listener};
use crate::keys::{self, KeyCode};
use std::{
    ffi::{c_char, c_void},
    ptr::null_mut,
    sync::{
        atomic::{AtomicBool, AtomicPtr, AtomicU64, Ordering::SeqCst},
        Arc, OnceLock,
    },
    thread,
    time::Duration,
};

type Ref = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
}

const HID_STATE: i32 = 1; // kCGEventSourceStateHIDSystemState
const HID_TAP: u32 = 0; // kCGHIDEventTap
const CLICK_STATE: u32 = 1; // kCGMouseEventClickState
const USER_DATA: u32 = 42; // kCGEventSourceUserData
const KEY_REPEAT: u32 = 8; // kCGKeyboardEventAutorepeat
const KEY_CODE: u32 = 9; // kCGKeyboardEventKeycode

const LEFT_DOWN: u32 = 1;
const LEFT_UP: u32 = 2;
const RIGHT_DOWN: u32 = 3;
const RIGHT_UP: u32 = 4;
const MOUSE_MOVED: u32 = 5;
const LEFT_DRAGGED: u32 = 6;
const RIGHT_DRAGGED: u32 = 7;
const KEY_DOWN: u32 = 10;
const KEY_UP: u32 = 11;
const FLAGS_CHANGED: u32 = 12;
const SYSTEM_DEFINED: u32 = 14;
const TAP_TIMED_OUT: u32 = 0xFFFF_FFFE;
const TAP_DISABLED: u32 = 0xFFFF_FFFF;

/// Marks the events this app sends, so shortcuts and recordings leave them out.
const OWN_EVENT: i64 = 0x414E_594B;

type TapCallback = extern "C" fn(proxy: Ref, kind: u32, event: Ref, info: Ref) -> Ref;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventSourceCreate(state: i32) -> Ref;
    fn CGEventSourceSetLocalEventsSuppressionInterval(source: Ref, seconds: f64);
    #[cfg(test)]
    fn CGEventSourceKeyState(state: i32, key: u16) -> bool;
    fn CGEventCreate(source: Ref) -> Ref;
    fn CGEventGetLocation(event: Ref) -> Point;
    fn CGEventCreateMouseEvent(source: Ref, kind: u32, at: Point, button: u32) -> Ref;
    fn CGEventCreateKeyboardEvent(source: Ref, key: u16, down: bool) -> Ref;
    fn CGEventCreateScrollWheelEvent2(source: Ref, unit: u32, count: u32, y: i32, x: i32, z: i32) -> Ref;
    fn CGEventKeyboardSetUnicodeString(event: Ref, length: usize, text: *const u16);
    fn CGEventSetIntegerValueField(event: Ref, field: u32, value: i64);
    fn CGEventGetIntegerValueField(event: Ref, field: u32) -> i64;
    fn CGEventGetFlags(event: Ref) -> u64;
    fn CGEventSetFlags(event: Ref, flags: u64);
    fn CGEventPost(tap: u32, event: Ref);
    fn CGEventTapCreate(tap: u32, place: u32, options: u32, mask: u64, callback: TapCallback, info: Ref) -> Ref;
    fn CGEventTapEnable(tap: Ref, enable: bool);
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFBooleanTrue: Ref;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
    static kCFRunLoopCommonModes: Ref;
    fn CFRelease(object: Ref);
    fn CFMachPortCreateRunLoopSource(allocator: Ref, port: Ref, order: isize) -> Ref;
    fn CFRunLoopGetCurrent() -> Ref;
    fn CFRunLoopAddSource(run_loop: Ref, source: Ref, mode: Ref);
    fn CFRunLoopRun();
    fn CFDictionaryCreate(
        allocator: Ref,
        keys: *const Ref,
        values: *const Ref,
        count: isize,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> Ref;
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    static kAXTrustedCheckOptionPrompt: Ref;
    fn AXIsProcessTrustedWithOptions(options: Ref) -> bool;
}

extern "C" {
    fn pthread_set_qos_class_self_np(class: u32, relative_priority: i32) -> i32;
}

#[link(name = "AppKit", kind = "framework")]
extern "C" {}

#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const c_char) -> Ref;
    fn sel_registerName(name: *const c_char) -> Ref;
    fn objc_msgSend();
    fn objc_autoreleasePoolPush() -> Ref;
    fn objc_autoreleasePoolPop(pool: Ref);
}

/// Without this, macOS delays short sleeps to save power and fast macros run slow.
pub fn raise_thread_priority() {
    const USER_INTERACTIVE: u32 = 0x21;
    unsafe { pthread_set_qos_class_self_np(USER_INTERACTIVE, 0) };
}

/// Is Accessibility access granted? With `ask`, macOS shows its permission prompt.
pub fn has_permission(ask: bool) -> bool {
    unsafe {
        if !ask {
            return AXIsProcessTrustedWithOptions(null_mut());
        }
        let options = CFDictionaryCreate(
            null_mut(),
            &kAXTrustedCheckOptionPrompt,
            &kCFBooleanTrue,
            1,
            &kCFTypeDictionaryKeyCallBacks,
            &kCFTypeDictionaryValueCallBacks,
        );
        let trusted = AXIsProcessTrustedWithOptions(options);
        CFRelease(options);
        trusted
    }
}

#[cfg(test)]
pub fn is_key_down(key: KeyCode) -> bool {
    unsafe { CGEventSourceKeyState(HID_STATE, key.mac) }
}

static LISTENER: OnceLock<Arc<dyn Listener>> = OnceLock::new();
static RECORDING: AtomicBool = AtomicBool::new(false);
static KEY_TAP: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
static MOUSE_TAP: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

/// Hears key presses for shortcuts and, while recording, everything the user does.
/// Starts working as soon as Accessibility access is granted.
pub fn listen(listener: Arc<dyn Listener>) {
    if LISTENER.set(listener).is_err() {
        return;
    }
    thread::spawn(|| unsafe {
        raise_thread_priority();
        while !has_permission(false) {
            thread::sleep(Duration::from_millis(700));
        }
        // The key tap can swallow shortcuts. The mouse tap only listens, and is
        // off unless recording, so it can never slow down the mouse.
        let keys = 1 << KEY_DOWN | 1 << KEY_UP | 1 << FLAGS_CHANGED | 1 << SYSTEM_DEFINED;
        let mouse = (LEFT_DOWN..=RIGHT_DRAGGED).fold(0, |mask, kind| mask | 1 << kind);
        for (slot, options, mask, callback) in
            [(&KEY_TAP, 0, keys, on_key as TapCallback), (&MOUSE_TAP, 1, mouse, on_mouse as TapCallback)]
        {
            let tap = loop {
                let tap = CGEventTapCreate(HID_TAP, 0, options, mask, callback, null_mut());
                if !tap.is_null() {
                    break tap;
                }
                thread::sleep(Duration::from_millis(700));
            };
            let source = CFMachPortCreateRunLoopSource(null_mut(), tap, 0);
            CFRunLoopAddSource(CFRunLoopGetCurrent(), source, kCFRunLoopCommonModes);
            CFRelease(source);
            slot.store(tap, SeqCst);
        }
        set_recording(RECORDING.load(SeqCst));
        CFRunLoopRun();
    });
}

pub fn set_recording(on: bool) {
    RECORDING.store(on, SeqCst);
    let tap = MOUSE_TAP.load(SeqCst);
    if !tap.is_null() {
        unsafe { CGEventTapEnable(tap, on) };
    }
}

fn is_own(event: Ref) -> bool {
    unsafe { CGEventGetIntegerValueField(event, USER_DATA) == OWN_EVENT }
}

extern "C" fn on_key(_: Ref, kind: u32, event: Ref, _: Ref) -> Ref {
    if kind == TAP_TIMED_OUT || kind == TAP_DISABLED {
        // Turning it on without access would block the keyboard.
        if has_permission(false) {
            unsafe { CGEventTapEnable(KEY_TAP.load(SeqCst), true) };
        }
        return event;
    }
    let Some(listener) = LISTENER.get() else { return event };
    if is_own(event) {
        return event;
    }
    let Some(press) = key_press(kind, event) else { return event };
    if kind != FLAGS_CHANGED && listener.key_press(press) {
        return null_mut();
    }
    if RECORDING.load(SeqCst) && !press.top_row && !press.repeat {
        listener.event(Event::Key { code: press.code, down: press.down });
    }
    event
}

fn key_press(kind: u32, event: Ref) -> Option<KeyPress> {
    let flags = unsafe { CGEventGetFlags(event) };
    let mods = [18, 19, 17, 20] // control, option, shift, command
        .iter()
        .enumerate()
        .fold(0, |mods, (i, bit)| mods | ((flags >> bit & 1) as u8) << i);
    if kind == SYSTEM_DEFINED {
        let (key, down) = media_key(event)?;
        let code = match key {
            3 | 145 => "F1",
            2 | 144 => "F2",
            22 => "F5",
            21 => "F6",
            18 | 20 => "F7",
            16 => "F8",
            17 | 19 => "F9",
            7 => "F10",
            1 => "F11",
            0 => "F12",
            _ => return None,
        };
        return Some(KeyPress { code, mods, down, repeat: false, top_row: true });
    }
    let number = unsafe { CGEventGetIntegerValueField(event, KEY_CODE) } as u16;
    // Mission Control, Launchpad or Spotlight, Dictation and Do Not Disturb.
    let top_row = match number {
        160 => Some("F3"),
        130 | 131 | 177 => Some("F4"),
        176 => Some("F5"),
        178 => Some("F6"),
        _ => None,
    };
    let code = top_row.or_else(|| keys::find(|k| k.mac == number))?;
    let down = if kind == FLAGS_CHANGED { flags & side_flag(number) != 0 } else { kind == KEY_DOWN };
    let repeat = kind == KEY_DOWN && unsafe { CGEventGetIntegerValueField(event, KEY_REPEAT) } != 0;
    Some(KeyPress { code, mods, down, repeat, top_row: top_row.is_some() })
}

/// The flags of a modifier key: which side is down, and the general flag.
fn side_flag(key: u16) -> u64 {
    match key {
        59 => 0x1,
        56 => 0x2,
        60 => 0x4,
        55 => 0x8,
        54 => 0x10,
        58 => 0x20,
        61 => 0x40,
        62 => 0x2000,
        _ => 0,
    }
}

fn general_flag(key: u16) -> u64 {
    match key {
        56 | 60 => 1 << 17,
        59 | 62 => 1 << 18,
        58 | 61 => 1 << 19,
        54 | 55 => 1 << 20,
        _ => 0,
    }
}

/// Reads media keys such as play/pause; only AppKit can decode them.
fn media_key(event: Ref) -> Option<(i64, bool)> {
    unsafe {
        let pool = objc_autoreleasePoolPush();
        let send = objc_msgSend as *const ();
        let get: extern "C" fn(Ref, Ref) -> isize = std::mem::transmute(send);
        let convert: extern "C" fn(Ref, Ref, Ref) -> Ref = std::mem::transmute(send);
        let ns_event = convert(
            objc_getClass(c"NSEvent".as_ptr()),
            sel_registerName(c"eventWithCGEvent:".as_ptr()),
            event,
        );
        let mut result = None;
        // The subtype is a short, so only its low 16 bits are valid.
        if !ns_event.is_null() && get(ns_event, sel_registerName(c"subtype".as_ptr())) as i16 == 8 {
            let data = get(ns_event, sel_registerName(c"data1".as_ptr())) as i64;
            result = match data >> 8 & 0xFF {
                0xA => Some((data >> 16 & 0xFFFF, true)),
                0xB => Some((data >> 16 & 0xFFFF, false)),
                _ => None,
            };
        }
        objc_autoreleasePoolPop(pool);
        result
    }
}

/// Moves a file to the Trash with NSFileManager. `path` is UTF-8.
pub fn move_to_trash(path: &[u8]) -> Result<(), String> {
    let path = std::ffi::CString::new(path).map_err(|e| e.to_string())?;
    unsafe {
        let pool = objc_autoreleasePoolPush();
        let send = objc_msgSend as *const ();
        let make: extern "C" fn(Ref, Ref, *const c_char) -> Ref = std::mem::transmute(send);
        let convert: extern "C" fn(Ref, Ref, Ref) -> Ref = std::mem::transmute(send);
        let get: extern "C" fn(Ref, Ref) -> Ref = std::mem::transmute(send);
        let trash: extern "C" fn(Ref, Ref, Ref, Ref, Ref) -> bool = std::mem::transmute(send);
        let class = |name: &std::ffi::CStr| objc_getClass(name.as_ptr());
        let method = |name: &std::ffi::CStr| sel_registerName(name.as_ptr());
        let string = make(class(c"NSString"), method(c"stringWithUTF8String:"), path.as_ptr());
        let url = convert(class(c"NSURL"), method(c"fileURLWithPath:"), string);
        let files = get(class(c"NSFileManager"), method(c"defaultManager"));
        let selector = method(c"trashItemAtURL:resultingItemURL:error:");
        let done = trash(files, selector, url, null_mut(), null_mut());
        objc_autoreleasePoolPop(pool);
        done.then_some(()).ok_or_else(|| "could not move it to the Trash".into())
    }
}

extern "C" fn on_mouse(_: Ref, kind: u32, event: Ref, _: Ref) -> Ref {
    if kind == TAP_TIMED_OUT || kind == TAP_DISABLED {
        if RECORDING.load(SeqCst) && has_permission(false) {
            unsafe { CGEventTapEnable(MOUSE_TAP.load(SeqCst), true) };
        }
        return event;
    }
    let Some(listener) = LISTENER.get() else { return event };
    if !RECORDING.load(SeqCst) || is_own(event) {
        return event;
    }
    let at = unsafe { CGEventGetLocation(event) };
    let (x, y) = (at.x.round() as i32, at.y.round() as i32);
    let button = |button, down| Event::Button { button, down, x, y };
    listener.event(match kind {
        LEFT_DOWN => button(Button::Left, true),
        LEFT_UP => button(Button::Left, false),
        RIGHT_DOWN => button(Button::Right, true),
        RIGHT_UP => button(Button::Right, false),
        _ => Event::Move { x, y },
    });
    event
}

/// Presses Do Not Disturb and play/pause the way a MacBook keyboard does.
#[cfg(test)]
pub fn press_top_row() {
    unsafe {
        post(CGEventCreateKeyboardEvent(null_mut(), 178, true), 0);
        post(CGEventCreateKeyboardEvent(null_mut(), 178, false), 0);
        type Make = extern "C" fn(Ref, Ref, usize, Point, usize, f64, isize, Ref, i16, isize, isize) -> Ref;
        let send = objc_msgSend as *const ();
        let make: Make = std::mem::transmute(send);
        let cg: extern "C" fn(Ref, Ref) -> Ref = std::mem::transmute(send);
        let selector = c"otherEventWithType:location:modifierFlags:timestamp:windowNumber:context:subtype:data1:data2:";
        for state in [0xA, 0xB] {
            let event = make(
                objc_getClass(c"NSEvent".as_ptr()),
                sel_registerName(selector.as_ptr()),
                SYSTEM_DEFINED as usize,
                Point { x: 0.0, y: 0.0 },
                state << 8,
                0.0,
                0,
                null_mut(),
                8,
                (16 << 16 | state << 8) as isize,
                -1,
            );
            CGEventPost(HID_TAP, cg(event, sel_registerName(c"CGEvent".as_ptr())));
        }
    }
}

pub struct System {
    source: Ref,
    mark: i64,
    /// Flags of the modifier keys this app holds down.
    modifiers: AtomicU64,
    /// Which mouse button is held: 0 none, 1 left, 2 right. Moves become drags.
    held: AtomicU64,
}

// CGEventSource is a CF object that is safe to share between threads.
unsafe impl Send for System {}
unsafe impl Sync for System {}

impl System {
    pub fn new() -> Self {
        unsafe {
            let source = CGEventSourceCreate(HID_STATE);
            if !source.is_null() {
                // Otherwise the real mouse freezes for 0.25 s after each synthetic event.
                CGEventSourceSetLocalEventsSuppressionInterval(source, 0.0);
            }
            Self { source, mark: OWN_EVENT, modifiers: AtomicU64::new(0), held: AtomicU64::new(0) }
        }
    }

    /// Sends events that look like the user's own.
    #[cfg(test)]
    pub fn as_user() -> Self {
        Self { mark: 0, ..Self::new() }
    }

    fn location(&self) -> Point {
        unsafe {
            let event = CGEventCreate(self.source);
            if event.is_null() {
                return Point { x: 0.0, y: 0.0 };
            }
            let point = CGEventGetLocation(event);
            CFRelease(event);
            point
        }
    }
}

fn post(event: Ref, mark: i64) {
    if !event.is_null() {
        unsafe {
            CGEventSetIntegerValueField(event, USER_DATA, mark);
            CGEventPost(HID_TAP, event);
            CFRelease(event);
        }
    }
}

impl Input for System {
    fn cursor(&self) -> (i32, i32) {
        let p = self.location();
        (p.x.round() as i32, p.y.round() as i32)
    }

    fn move_to(&self, x: i32, y: i32) {
        let at = Point { x: x.into(), y: y.into() };
        let (kind, button) = match self.held.load(SeqCst) {
            1 => (LEFT_DRAGGED, 0),
            2 => (RIGHT_DRAGGED, 1),
            _ => (MOUSE_MOVED, 0),
        };
        post(unsafe { CGEventCreateMouseEvent(self.source, kind, at, button) }, self.mark);
    }

    fn button(&self, button: Button, down: bool, nth: u8, at: Option<(i32, i32)>) {
        let (kind, number) = match (button, down) {
            (Button::Left, true) => (LEFT_DOWN, 0),
            (Button::Left, false) => (LEFT_UP, 0),
            (Button::Right, true) => (RIGHT_DOWN, 1),
            (Button::Right, false) => (RIGHT_UP, 1),
        };
        self.held.store(if down { u64::from(number) + 1 } else { 0 }, SeqCst);
        // The system may still report the old location right after a move.
        let at = at.map_or_else(|| self.location(), |(x, y)| Point { x: x.into(), y: y.into() });
        unsafe {
            let event = CGEventCreateMouseEvent(self.source, kind, at, number);
            if !event.is_null() {
                CGEventSetIntegerValueField(event, CLICK_STATE, nth.into());
            }
            post(event, self.mark);
        }
    }

    fn key(&self, key: KeyCode, down: bool) {
        let own = side_flag(key.mac) | general_flag(key.mac);
        if own != 0 && down {
            self.modifiers.fetch_or(own, SeqCst);
        } else if own != 0 {
            self.modifiers.fetch_and(!own, SeqCst);
        }
        unsafe {
            let event = CGEventCreateKeyboardEvent(self.source, key.mac, down);
            if !event.is_null() {
                let held = self.modifiers.load(SeqCst);
                let flags = CGEventGetFlags(event);
                CGEventSetFlags(event, if down { flags | held } else { flags & !own | held });
            }
            post(event, self.mark);
        }
    }

    fn text(&self, text: &str) {
        // One event takes at most 20 UTF-16 units; characters must stay whole.
        let mut parts: Vec<Vec<u16>> = vec![vec![]];
        for c in text.chars() {
            if parts.last().is_some_and(|p| p.len() + c.len_utf16() > 20) {
                parts.push(vec![]);
            }
            let mut units = [0; 2];
            parts.last_mut().unwrap().extend_from_slice(c.encode_utf16(&mut units));
        }
        for part in parts {
            for down in [true, false] {
                unsafe {
                    let event = CGEventCreateKeyboardEvent(self.source, 0, down);
                    if !event.is_null() {
                        CGEventSetFlags(event, 0);
                        CGEventKeyboardSetUnicodeString(event, part.len(), part.as_ptr());
                    }
                    post(event, self.mark);
                }
            }
        }
    }

    fn scroll(&self, direction: Direction) {
        const LINES: u32 = 1; // kCGScrollEventUnitLine
        let (x, y) = match direction {
            Direction::Up => (0, 3),
            Direction::Down => (0, -3),
            Direction::Left => (3, 0),
            Direction::Right => (-3, 0),
        };
        post(unsafe { CGEventCreateScrollWheelEvent2(self.source, LINES, 2, y, x, 0) }, self.mark);
    }
}
