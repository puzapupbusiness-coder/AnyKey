//! Physical key table. Keys are stored as the browser's `KeyboardEvent.code`,
//! so the right key is pressed on every keyboard layout.

/// (code, macOS virtual key code, Windows scan code; 0xE0xx = extended)
#[rustfmt::skip]
const KEYS: &[(&str, u16, u16)] = &[
    ("KeyA", 0, 0x1E), ("KeyB", 11, 0x30), ("KeyC", 8, 0x2E), ("KeyD", 2, 0x20),
    ("KeyE", 14, 0x12), ("KeyF", 3, 0x21), ("KeyG", 5, 0x22), ("KeyH", 4, 0x23),
    ("KeyI", 34, 0x17), ("KeyJ", 38, 0x24), ("KeyK", 40, 0x25), ("KeyL", 37, 0x26),
    ("KeyM", 46, 0x32), ("KeyN", 45, 0x31), ("KeyO", 31, 0x18), ("KeyP", 35, 0x19),
    ("KeyQ", 12, 0x10), ("KeyR", 15, 0x13), ("KeyS", 1, 0x1F), ("KeyT", 17, 0x14),
    ("KeyU", 32, 0x16), ("KeyV", 9, 0x2F), ("KeyW", 13, 0x11), ("KeyX", 7, 0x2D),
    ("KeyY", 16, 0x15), ("KeyZ", 6, 0x2C),
    ("Digit1", 18, 0x02), ("Digit2", 19, 0x03), ("Digit3", 20, 0x04), ("Digit4", 21, 0x05),
    ("Digit5", 23, 0x06), ("Digit6", 22, 0x07), ("Digit7", 26, 0x08), ("Digit8", 28, 0x09),
    ("Digit9", 25, 0x0A), ("Digit0", 29, 0x0B),
    ("Minus", 27, 0x0C), ("Equal", 24, 0x0D), ("BracketLeft", 33, 0x1A), ("BracketRight", 30, 0x1B),
    ("Semicolon", 41, 0x27), ("Quote", 39, 0x28), ("Backquote", 50, 0x29), ("Backslash", 42, 0x2B),
    ("IntlBackslash", 10, 0x56), ("Comma", 43, 0x33), ("Period", 47, 0x34), ("Slash", 44, 0x35),
    ("Escape", 53, 0x01), ("Backspace", 51, 0x0E), ("Tab", 48, 0x0F), ("Enter", 36, 0x1C), ("Space", 49, 0x39),
    ("F1", 122, 0x3B), ("F2", 120, 0x3C), ("F3", 99, 0x3D), ("F4", 118, 0x3E),
    ("F5", 96, 0x3F), ("F6", 97, 0x40), ("F7", 98, 0x41), ("F8", 100, 0x42),
    ("F9", 101, 0x43), ("F10", 109, 0x44), ("F11", 103, 0x57), ("F12", 111, 0x58),
    ("Numpad7", 89, 0x47), ("Numpad8", 91, 0x48), ("Numpad9", 92, 0x49), ("NumpadSubtract", 78, 0x4A),
    ("Numpad4", 86, 0x4B), ("Numpad5", 87, 0x4C), ("Numpad6", 88, 0x4D), ("NumpadAdd", 69, 0x4E),
    ("Numpad1", 83, 0x4F), ("Numpad2", 84, 0x50), ("Numpad3", 85, 0x51), ("Numpad0", 82, 0x52),
    ("NumpadDecimal", 65, 0x53), ("NumpadMultiply", 67, 0x37),
    ("NumpadEnter", 76, 0xE01C), ("NumpadDivide", 75, 0xE035),
    ("ArrowUp", 126, 0xE048), ("ArrowLeft", 123, 0xE04B), ("ArrowRight", 124, 0xE04D), ("ArrowDown", 125, 0xE050),
    ("Home", 115, 0xE047), ("End", 119, 0xE04F), ("PageUp", 116, 0xE049), ("PageDown", 121, 0xE051),
    ("Delete", 117, 0xE053),
    ("ShiftLeft", 56, 0x2A), ("ShiftRight", 60, 0x36), ("ControlLeft", 59, 0x1D), ("ControlRight", 62, 0xE01D),
    ("AltLeft", 58, 0x38), ("AltRight", 61, 0xE038), ("MetaLeft", 55, 0xE05B), ("MetaRight", 54, 0xE05C),
];

#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(dead_code)] // each platform reads only its own field
pub struct KeyCode {
    pub mac: u16,
    pub scan: u16,
}

pub fn lookup(code: &str) -> Option<KeyCode> {
    KEYS.iter()
        .find(|k| k.0 == code)
        .map(|&(_, mac, scan)| KeyCode { mac, scan })
}

/// The code of a key the user pressed.
pub fn find(matches: impl Fn(KeyCode) -> bool) -> Option<&'static str> {
    KEYS.iter().find(|&&(_, mac, scan)| matches(KeyCode { mac, scan })).map(|k| k.0)
}

/// Shift, Ctrl, Alt and Cmd / Win.
pub fn is_modifier(code: &str) -> bool {
    ["Shift", "Control", "Alt", "Meta"].iter().any(|m| code.starts_with(m))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn table_has_no_duplicates() {
        assert_eq!(KEYS.iter().map(|k| k.0).collect::<HashSet<_>>().len(), KEYS.len());
        assert_eq!(KEYS.iter().map(|k| k.1).collect::<HashSet<_>>().len(), KEYS.len());
        assert_eq!(KEYS.iter().map(|k| k.2).collect::<HashSet<_>>().len(), KEYS.len());
    }

    #[test]
    fn unknown_key_is_rejected() {
        assert!(lookup("KeyA").is_some());
        assert!(lookup("Nope").is_none());
    }
}
