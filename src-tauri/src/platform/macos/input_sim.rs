use crate::models::{KeyBinding, Modifier};
use crate::platform::KeyOutputBackend;
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr;

type CGEventSourceRef = *mut c_void;
type CGEventRef = *mut c_void;
type CGKeyCode = u16;
type CGEventFlags = u64;

#[repr(C)]
#[derive(Copy, Clone)]
struct CGPoint {
    x: f64,
    y: f64,
}

const K_CG_EVENT_SOURCE_STATE_HID_SYSTEM_STATE: i32 = 1;
const K_CG_HID_EVENT_TAP: u32 = 0;

const K_CG_EVENT_LEFT_MOUSE_DOWN: u32 = 1;
const K_CG_EVENT_LEFT_MOUSE_UP: u32 = 2;
const K_CG_EVENT_RIGHT_MOUSE_DOWN: u32 = 3;
const K_CG_EVENT_RIGHT_MOUSE_UP: u32 = 4;
const K_CG_EVENT_OTHER_MOUSE_DOWN: u32 = 25;
const K_CG_EVENT_OTHER_MOUSE_UP: u32 = 26;

const K_CG_MOUSE_BUTTON_LEFT: u32 = 0;
const K_CG_MOUSE_BUTTON_RIGHT: u32 = 1;
const K_CG_MOUSE_BUTTON_CENTER: u32 = 2;

const K_CG_EVENT_FLAG_MASK_SHIFT: u64 = 0x0002_0000;
const K_CG_EVENT_FLAG_MASK_CONTROL: u64 = 0x0004_0000;
const K_CG_EVENT_FLAG_MASK_ALTERNATE: u64 = 0x0008_0000;
const K_CG_EVENT_FLAG_MASK_COMMAND: u64 = 0x0010_0000;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventSourceCreate(state_id: i32) -> CGEventSourceRef;
    fn CGEventCreate(source: CGEventSourceRef) -> CGEventRef;
    fn CGEventGetLocation(event: CGEventRef) -> CGPoint;
    fn CGEventCreateKeyboardEvent(
        source: CGEventSourceRef,
        virtual_key: CGKeyCode,
        key_down: bool,
    ) -> CGEventRef;
    fn CGEventCreateMouseEvent(
        source: CGEventSourceRef,
        mouse_type: u32,
        mouse_cursor_position: CGPoint,
        mouse_button: u32,
    ) -> CGEventRef;
    fn CGEventSetFlags(event: CGEventRef, flags: CGEventFlags);
    fn CGEventPost(tap: u32, event: CGEventRef);
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(cf: *const c_void);
}

pub struct MacOsKeyOutput {
    active_modifier_counts: HashMap<Modifier, usize>,
}

impl MacOsKeyOutput {
    pub fn new() -> Self {
        Self {
            active_modifier_counts: HashMap::new(),
        }
    }

    fn current_flags(&self) -> CGEventFlags {
        let mut flags = 0u64;
        for (m, count) in &self.active_modifier_counts {
            if *count > 0 {
                flags |= modifier_to_flag(*m);
            }
        }
        flags
    }

    fn post_key(&self, keycode: CGKeyCode, key_down: bool, flags: CGEventFlags) {
        unsafe {
            let source = CGEventSourceCreate(K_CG_EVENT_SOURCE_STATE_HID_SYSTEM_STATE);
            let event = CGEventCreateKeyboardEvent(source, keycode, key_down);
            if !event.is_null() {
                CGEventSetFlags(event, flags);
                CGEventPost(K_CG_HID_EVENT_TAP, event);
                CFRelease(event as *const c_void);
            }
            if !source.is_null() {
                CFRelease(source as *const c_void);
            }
        }
    }

    fn post_mouse(&self, mouse_key: &str, down: bool, flags: CGEventFlags) {
        let (event_type, button) = match (mouse_key, down) {
            ("MouseLeft", true) => (K_CG_EVENT_LEFT_MOUSE_DOWN, K_CG_MOUSE_BUTTON_LEFT),
            ("MouseLeft", false) => (K_CG_EVENT_LEFT_MOUSE_UP, K_CG_MOUSE_BUTTON_LEFT),
            ("MouseRight", true) => (K_CG_EVENT_RIGHT_MOUSE_DOWN, K_CG_MOUSE_BUTTON_RIGHT),
            ("MouseRight", false) => (K_CG_EVENT_RIGHT_MOUSE_UP, K_CG_MOUSE_BUTTON_RIGHT),
            ("MouseMiddle", true) => (K_CG_EVENT_OTHER_MOUSE_DOWN, K_CG_MOUSE_BUTTON_CENTER),
            ("MouseMiddle", false) => (K_CG_EVENT_OTHER_MOUSE_UP, K_CG_MOUSE_BUTTON_CENTER),
            _ => return,
        };

        unsafe {
            let dummy = CGEventCreate(ptr::null_mut());
            if dummy.is_null() {
                return;
            }
            let pos = CGEventGetLocation(dummy);
            CFRelease(dummy as *const c_void);

            let source = CGEventSourceCreate(K_CG_EVENT_SOURCE_STATE_HID_SYSTEM_STATE);
            let event = CGEventCreateMouseEvent(source, event_type, pos, button);
            if !event.is_null() {
                if flags != 0 {
                    CGEventSetFlags(event, flags);
                }
                CGEventPost(K_CG_HID_EVENT_TAP, event);
                CFRelease(event as *const c_void);
            }
            if !source.is_null() {
                CFRelease(source as *const c_void);
            }
        }
    }

    fn increment_modifier(&mut self, m: Modifier) {
        let entry = self.active_modifier_counts.entry(m).or_insert(0);
        *entry += 1;
        if *entry == 1 {
            let flags = self.current_flags();
            self.post_key(modifier_to_keycode(m), true, flags);
        }
    }

    fn decrement_modifier(&mut self, m: Modifier) {
        let should_release = if let Some(entry) = self.active_modifier_counts.get_mut(&m) {
            if *entry > 0 {
                *entry -= 1;
                *entry == 0
            } else {
                false
            }
        } else {
            false
        };
        if should_release {
            let flags = self.current_flags();
            self.post_key(modifier_to_keycode(m), false, flags);
        }
    }
}

impl KeyOutputBackend for MacOsKeyOutput {
    fn key_down(&mut self, binding: &KeyBinding) {
        if matches!(
            binding.key.as_str(),
            "MouseLeft" | "MouseRight" | "MouseMiddle"
        ) {
            for &m in &binding.modifiers {
                self.increment_modifier(m);
            }
            let flags = self.current_flags();
            self.post_mouse(&binding.key, true, flags);
            return;
        }

        if let Some(standalone_mod) = standalone_modifier_from_key(&binding.key) {
            self.increment_modifier(standalone_mod);
            return;
        }

        let Some(keycode) = canonical_key_to_macos_keycode(&binding.key) else {
            return;
        };

        for &m in &binding.modifiers {
            self.increment_modifier(m);
        }
        let flags = self.current_flags();
        self.post_key(keycode, true, flags);
    }

    fn key_up(&mut self, binding: &KeyBinding) {
        if matches!(
            binding.key.as_str(),
            "MouseLeft" | "MouseRight" | "MouseMiddle"
        ) {
            let flags = self.current_flags();
            self.post_mouse(&binding.key, false, flags);
            for &m in binding.modifiers.iter().rev() {
                self.decrement_modifier(m);
            }
            return;
        }

        if let Some(standalone_mod) = standalone_modifier_from_key(&binding.key) {
            self.decrement_modifier(standalone_mod);
            return;
        }

        let Some(keycode) = canonical_key_to_macos_keycode(&binding.key) else {
            return;
        };

        let flags = self.current_flags();
        self.post_key(keycode, false, flags);

        for &m in binding.modifiers.iter().rev() {
            self.decrement_modifier(m);
        }
    }

    fn release_all_modifiers(&mut self) {
        let mods: Vec<Modifier> = self
            .active_modifier_counts
            .iter()
            .filter_map(|(m, c)| if *c > 0 { Some(*m) } else { None })
            .collect();
        self.active_modifier_counts.clear();
        for m in mods {
            self.post_key(modifier_to_keycode(m), false, 0);
        }
    }
}

fn modifier_to_flag(m: Modifier) -> CGEventFlags {
    match m {
        Modifier::Shift => K_CG_EVENT_FLAG_MASK_SHIFT,
        Modifier::Ctrl => K_CG_EVENT_FLAG_MASK_CONTROL,
        Modifier::Alt => K_CG_EVENT_FLAG_MASK_ALTERNATE,
        Modifier::Meta => K_CG_EVENT_FLAG_MASK_COMMAND,
    }
}

fn modifier_to_keycode(m: Modifier) -> CGKeyCode {
    match m {
        Modifier::Meta => 55,
        Modifier::Shift => 56,
        Modifier::Alt => 58,
        Modifier::Ctrl => 59,
    }
}

fn standalone_modifier_from_key(key: &str) -> Option<Modifier> {
    match key {
        "MetaLeft" | "MetaRight" => Some(Modifier::Meta),
        "ControlLeft" | "ControlRight" => Some(Modifier::Ctrl),
        "AltLeft" | "AltRight" => Some(Modifier::Alt),
        "ShiftLeft" | "ShiftRight" => Some(Modifier::Shift),
        _ => None,
    }
}

pub fn canonical_key_to_macos_keycode(key: &str) -> Option<CGKeyCode> {
    let code = match key {
        "KeyA" => 0,
        "KeyS" => 1,
        "KeyD" => 2,
        "KeyF" => 3,
        "KeyH" => 4,
        "KeyG" => 5,
        "KeyZ" => 6,
        "KeyX" => 7,
        "KeyC" => 8,
        "KeyV" => 9,
        "KeyB" => 11,
        "KeyQ" => 12,
        "KeyW" => 13,
        "KeyE" => 14,
        "KeyR" => 15,
        "KeyY" => 16,
        "KeyT" => 17,
        "Digit1" => 18,
        "Digit2" => 19,
        "Digit3" => 20,
        "Digit4" => 21,
        "Digit6" => 22,
        "Digit5" => 23,
        "Equal" => 24,
        "Digit9" => 25,
        "Digit7" => 26,
        "Minus" => 27,
        "Digit8" => 28,
        "Digit0" => 29,
        "BracketRight" => 30,
        "KeyO" => 31,
        "KeyU" => 32,
        "BracketLeft" => 33,
        "KeyI" => 34,
        "KeyP" => 35,
        "Enter" => 36,
        "KeyL" => 37,
        "KeyJ" => 38,
        "Quote" => 39,
        "KeyK" => 40,
        "Semicolon" => 41,
        "Backslash" => 42,
        "Comma" => 43,
        "Slash" => 44,
        "KeyN" => 45,
        "KeyM" => 46,
        "Period" => 47,
        "Tab" => 48,
        "Space" => 49,
        "Backquote" => 50,
        "Backspace" => 51,
        "Escape" => 53,
        "MetaRight" => 54,
        "MetaLeft" => 55,
        "ShiftLeft" => 56,
        "CapsLock" => 57,
        "AltLeft" => 58,
        "ControlLeft" => 59,
        "ShiftRight" => 60,
        "AltRight" => 61,
        "ControlRight" => 62,
        "NumpadDecimal" => 65,
        "NumpadMultiply" => 67,
        "NumpadAdd" => 69,
        "NumpadDivide" => 75,
        "NumpadEnter" => 76,
        "NumpadSubtract" => 78,
        "Numpad0" => 82,
        "Numpad1" => 83,
        "Numpad2" => 84,
        "Numpad3" => 85,
        "Numpad4" => 86,
        "Numpad5" => 87,
        "Numpad6" => 88,
        "Numpad7" => 89,
        "Numpad8" => 91,
        "Numpad9" => 92,
        "F5" => 96,
        "F6" => 97,
        "F7" => 98,
        "F3" => 99,
        "F8" => 100,
        "F9" => 101,
        "F11" => 103,
        "F10" => 109,
        "F12" => 111,
        "Home" => 115,
        "PageUp" => 116,
        "Delete" => 117,
        "F4" => 118,
        "End" => 119,
        "F2" => 120,
        "PageDown" => 121,
        "F1" => 122,
        "ArrowLeft" => 123,
        "ArrowRight" => 124,
        "ArrowDown" => 125,
        "ArrowUp" => 126,
        _ => return None,
    };
    Some(code)
}
