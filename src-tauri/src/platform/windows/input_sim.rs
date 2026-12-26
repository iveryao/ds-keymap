//! Windows 原生键鼠全局模拟（基于 Win32 user32.dll SendInput，免驱免管理员权限）

use crate::models::{KeyBinding, Modifier};
use crate::platform::KeyOutputBackend;
use std::collections::HashMap;
use std::mem::size_of;

const INPUT_MOUSE: u32 = 0;
const INPUT_KEYBOARD: u32 = 1;

const KEYEVENTF_EXTENDEDKEY: u32 = 0x0001;
const KEYEVENTF_KEYUP: u32 = 0x0002;

const MOUSEEVENTF_LEFTDOWN: u32 = 0x0002;
const MOUSEEVENTF_LEFTUP: u32 = 0x0004;
const MOUSEEVENTF_RIGHTDOWN: u32 = 0x0008;
const MOUSEEVENTF_RIGHTUP: u32 = 0x0010;
const MOUSEEVENTF_MIDDLEDOWN: u32 = 0x0020;
const MOUSEEVENTF_MIDDLEUP: u32 = 0x0040;

#[repr(C)]
#[derive(Copy, Clone)]
struct MouseInput {
    dx: i32,
    dy: i32,
    mouse_data: u32,
    dw_flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct KeybdInput {
    w_vk: u16,
    w_scan: u16,
    dw_flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[repr(C)]
#[derive(Copy, Clone)]
#[allow(dead_code)]
struct HardwareInput {
    u_msg: u32,
    w_param_l: u16,
    w_param_h: u16,
}

#[repr(C)]
union InputUnion {
    mi: MouseInput,
    ki: KeybdInput,
    hi: HardwareInput,
}

#[repr(C)]
struct Input {
    r#type: u32,
    u: InputUnion,
}

#[link(name = "user32")]
extern "system" {
    fn SendInput(c_inputs: u32, p_inputs: *const Input, cb_size: i32) -> u32;
    fn MapVirtualKeyW(u_code: u32, u_map_type: u32) -> u32;
}

pub struct WindowsKeyOutput {
    active_modifier_counts: HashMap<Modifier, usize>,
}

impl WindowsKeyOutput {
    pub fn new() -> Self {
        Self {
            active_modifier_counts: HashMap::new(),
        }
    }

    fn send_vk(&self, vk: u16, extended: bool, down: bool) {
        let scan = unsafe { MapVirtualKeyW(vk as u32, 0) as u16 };
        let mut flags = if down { 0 } else { KEYEVENTF_KEYUP };
        if extended {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        let input = Input {
            r#type: INPUT_KEYBOARD,
            u: InputUnion {
                ki: KeybdInput {
                    w_vk: vk,
                    w_scan: scan,
                    dw_flags: flags,
                    time: 0,
                    dw_extra_info: 0,
                },
            },
        };
        unsafe {
            SendInput(1, &input, size_of::<Input>() as i32);
        }
    }

    fn send_mouse(&self, mouse_key: &str, down: bool) {
        let dw_flags = match (mouse_key, down) {
            ("MouseLeft", true) => MOUSEEVENTF_LEFTDOWN,
            ("MouseLeft", false) => MOUSEEVENTF_LEFTUP,
            ("MouseRight", true) => MOUSEEVENTF_RIGHTDOWN,
            ("MouseRight", false) => MOUSEEVENTF_RIGHTUP,
            ("MouseMiddle", true) => MOUSEEVENTF_MIDDLEDOWN,
            ("MouseMiddle", false) => MOUSEEVENTF_MIDDLEUP,
            _ => return,
        };
        let input = Input {
            r#type: INPUT_MOUSE,
            u: InputUnion {
                mi: MouseInput {
                    dx: 0,
                    dy: 0,
                    mouse_data: 0,
                    dw_flags,
                    time: 0,
                    dw_extra_info: 0,
                },
            },
        };
        unsafe {
            SendInput(1, &input, size_of::<Input>() as i32);
        }
    }

    fn increment_modifier(&mut self, m: Modifier) {
        let entry = self.active_modifier_counts.entry(m).or_insert(0);
        *entry += 1;
        if *entry == 1 {
            let (vk, ext) = modifier_to_vk(m);
            self.send_vk(vk, ext, true);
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
            let (vk, ext) = modifier_to_vk(m);
            self.send_vk(vk, ext, false);
        }
    }
}

impl KeyOutputBackend for WindowsKeyOutput {
    fn key_down(&mut self, binding: &KeyBinding) {
        if matches!(
            binding.key.as_str(),
            "MouseLeft" | "MouseRight" | "MouseMiddle"
        ) {
            for &m in &binding.modifiers {
                self.increment_modifier(m);
            }
            self.send_mouse(&binding.key, true);
            return;
        }

        if let Some(standalone_mod) = standalone_modifier_from_key(&binding.key) {
            self.increment_modifier(standalone_mod);
            return;
        }

        let Some((vk, ext)) = canonical_key_to_win_vk(&binding.key) else {
            return;
        };

        for &m in &binding.modifiers {
            self.increment_modifier(m);
        }
        self.send_vk(vk, ext, true);
    }

    fn key_up(&mut self, binding: &KeyBinding) {
        if matches!(
            binding.key.as_str(),
            "MouseLeft" | "MouseRight" | "MouseMiddle"
        ) {
            self.send_mouse(&binding.key, false);
            for &m in binding.modifiers.iter().rev() {
                self.decrement_modifier(m);
            }
            return;
        }

        if let Some(standalone_mod) = standalone_modifier_from_key(&binding.key) {
            self.decrement_modifier(standalone_mod);
            return;
        }

        let Some((vk, ext)) = canonical_key_to_win_vk(&binding.key) else {
            return;
        };

        self.send_vk(vk, ext, false);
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
            let (vk, ext) = modifier_to_vk(m);
            self.send_vk(vk, ext, false);
        }
    }
}

fn modifier_to_vk(m: Modifier) -> (u16, bool) {
    match m {
        Modifier::Meta => (0x5B, true),   // VK_LWIN
        Modifier::Ctrl => (0xA2, false),  // VK_LCONTROL
        Modifier::Alt => (0xA4, false),   // VK_LMENU
        Modifier::Shift => (0xA0, false), // VK_LSHIFT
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

fn canonical_key_to_win_vk(key: &str) -> Option<(u16, bool)> {
    let pair = match key {
        "KeyA" => (0x41, false),
        "KeyB" => (0x42, false),
        "KeyC" => (0x43, false),
        "KeyD" => (0x44, false),
        "KeyE" => (0x45, false),
        "KeyF" => (0x46, false),
        "KeyG" => (0x47, false),
        "KeyH" => (0x48, false),
        "KeyI" => (0x49, false),
        "KeyJ" => (0x4A, false),
        "KeyK" => (0x4B, false),
        "KeyL" => (0x4C, false),
        "KeyM" => (0x4D, false),
        "KeyN" => (0x4E, false),
        "KeyO" => (0x4F, false),
        "KeyP" => (0x50, false),
        "KeyQ" => (0x51, false),
        "KeyR" => (0x52, false),
        "KeyS" => (0x53, false),
        "KeyT" => (0x54, false),
        "KeyU" => (0x55, false),
        "KeyV" => (0x56, false),
        "KeyW" => (0x57, false),
        "KeyX" => (0x58, false),
        "KeyY" => (0x59, false),
        "KeyZ" => (0x5A, false),
        "Digit0" => (0x30, false),
        "Digit1" => (0x31, false),
        "Digit2" => (0x32, false),
        "Digit3" => (0x33, false),
        "Digit4" => (0x34, false),
        "Digit5" => (0x35, false),
        "Digit6" => (0x36, false),
        "Digit7" => (0x37, false),
        "Digit8" => (0x38, false),
        "Digit9" => (0x39, false),
        "Backspace" => (0x08, false),
        "Tab" => (0x09, false),
        "Enter" => (0x0D, false),
        "CapsLock" => (0x14, false),
        "Escape" => (0x1B, false),
        "Space" => (0x20, false),
        "PageUp" => (0x21, true),
        "PageDown" => (0x22, true),
        "End" => (0x23, true),
        "Home" => (0x24, true),
        "ArrowLeft" => (0x25, true),
        "ArrowUp" => (0x26, true),
        "ArrowRight" => (0x27, true),
        "ArrowDown" => (0x28, true),
        "Delete" => (0x2E, true),
        "MetaLeft" => (0x5B, true),
        "MetaRight" => (0x5C, true),
        "Numpad0" => (0x60, false),
        "Numpad1" => (0x61, false),
        "Numpad2" => (0x62, false),
        "Numpad3" => (0x63, false),
        "Numpad4" => (0x64, false),
        "Numpad5" => (0x65, false),
        "Numpad6" => (0x66, false),
        "Numpad7" => (0x67, false),
        "Numpad8" => (0x68, false),
        "Numpad9" => (0x69, false),
        "NumpadMultiply" => (0x6A, false),
        "NumpadAdd" => (0x6B, false),
        "NumpadSubtract" => (0x6D, false),
        "NumpadDecimal" => (0x6E, false),
        "NumpadDivide" => (0x6F, true),
        "NumpadEnter" => (0x0D, true),
        "F1" => (0x70, false),
        "F2" => (0x71, false),
        "F3" => (0x72, false),
        "F4" => (0x73, false),
        "F5" => (0x74, false),
        "F6" => (0x75, false),
        "F7" => (0x76, false),
        "F8" => (0x77, false),
        "F9" => (0x78, false),
        "F10" => (0x79, false),
        "F11" => (0x7A, false),
        "F12" => (0x7B, false),
        "ShiftLeft" => (0xA0, false),
        "ShiftRight" => (0xA1, false),
        "ControlLeft" => (0xA2, false),
        "ControlRight" => (0xA3, true),
        "AltLeft" => (0xA4, false),
        "AltRight" => (0xA5, true),
        "Semicolon" => (0xBA, false),
        "Equal" => (0xBB, false),
        "Comma" => (0xBC, false),
        "Minus" => (0xBD, false),
        "Period" => (0xBE, false),
        "Slash" => (0xBF, false),
        "Backquote" => (0xC0, false),
        "BracketLeft" => (0xDB, false),
        "Backslash" => (0xDC, false),
        "BracketRight" => (0xDD, false),
        "Quote" => (0xDE, false),
        _ => return None,
    };
    Some(pair)
}
