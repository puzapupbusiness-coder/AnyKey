use super::{Button, Input};
use crate::keys::KeyCode;
use std::ffi::c_void;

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
const MOUSE_MOVED: u32 = 5;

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
    fn CGEventSetIntegerValueField(event: Ref, field: u32, value: i64);
    fn CGEventPost(tap: u32, event: Ref);
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFBooleanTrue: Ref;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
    fn CFRelease(object: Ref);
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

/// Without this, macOS delays short sleeps to save power and fast macros run slow.
pub fn raise_thread_priority() {
    const USER_INTERACTIVE: u32 = 0x21;
    unsafe { pthread_set_qos_class_self_np(USER_INTERACTIVE, 0) };
}

/// Is Accessibility access granted? With `ask`, macOS shows its permission prompt.
pub fn has_permission(ask: bool) -> bool {
    unsafe {
        if !ask {
            return AXIsProcessTrustedWithOptions(std::ptr::null_mut());
        }
        let options = CFDictionaryCreate(
            std::ptr::null_mut(),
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

pub struct System {
    source: Ref,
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
            Self { source }
        }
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

fn post(event: Ref) {
    if !event.is_null() {
        unsafe {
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
        post(unsafe { CGEventCreateMouseEvent(self.source, MOUSE_MOVED, at, 0) });
    }

    fn button(&self, button: Button, down: bool, nth: u8) {
        let (kind, number) = match (button, down) {
            (Button::Left, true) => (1, 0),
            (Button::Left, false) => (2, 0),
            (Button::Right, true) => (3, 1),
            (Button::Right, false) => (4, 1),
        };
        unsafe {
            let event = CGEventCreateMouseEvent(self.source, kind, self.location(), number);
            if !event.is_null() {
                CGEventSetIntegerValueField(event, CLICK_STATE, nth.into());
            }
            post(event);
        }
    }

    fn key(&self, key: KeyCode, down: bool) {
        post(unsafe { CGEventCreateKeyboardEvent(self.source, key.mac, down) });
    }
}
