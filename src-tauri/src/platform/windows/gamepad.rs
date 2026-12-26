//! Windows XInput 手柄监听实现（动态加载系统 DLL，零额外运行库依赖）
//! 预留分层扩展点：后续可按需接入 DirectInput / Raw HID / Windows.Gaming.Input (GameInput)

use crate::core::mapper::RawGamepadSnapshot;
use crate::models::{ControlId, ControllerInfo};
use std::collections::HashSet;
use std::ffi::{c_char, c_void};
use std::thread;
use std::time::Duration;

type HModule = *mut c_void;
type FarProc = *const c_void;
type XInputGetStateFn = unsafe extern "system" fn(u32, *mut XInputState) -> u32;

const ERROR_SUCCESS: u32 = 0;

const XINPUT_GAMEPAD_DPAD_UP: u16 = 0x0001;
const XINPUT_GAMEPAD_DPAD_DOWN: u16 = 0x0002;
const XINPUT_GAMEPAD_DPAD_LEFT: u16 = 0x0004;
const XINPUT_GAMEPAD_DPAD_RIGHT: u16 = 0x0008;
const XINPUT_GAMEPAD_START: u16 = 0x0010;
const XINPUT_GAMEPAD_BACK: u16 = 0x0020;
const XINPUT_GAMEPAD_LEFT_THUMB: u16 = 0x0040;
const XINPUT_GAMEPAD_RIGHT_THUMB: u16 = 0x0080;
const XINPUT_GAMEPAD_LEFT_SHOULDER: u16 = 0x0100;
const XINPUT_GAMEPAD_RIGHT_SHOULDER: u16 = 0x0200;
const XINPUT_GAMEPAD_GUIDE: u16 = 0x0400; // 仅 XInputGetStateEx (ordinal 100) 返回
const XINPUT_GAMEPAD_A: u16 = 0x1000;
const XINPUT_GAMEPAD_B: u16 = 0x2000;
const XINPUT_GAMEPAD_X: u16 = 0x4000;
const XINPUT_GAMEPAD_Y: u16 = 0x8000;

#[repr(C)]
#[derive(Copy, Clone, Default, PartialEq, Eq)]
struct XInputGamepad {
    w_buttons: u16,
    b_left_trigger: u8,
    b_right_trigger: u8,
    s_thumb_lx: i16,
    s_thumb_ly: i16,
    s_thumb_rx: i16,
    s_thumb_ry: i16,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
#[allow(dead_code)]
struct XInputState {
    dw_packet_number: u32,
    gamepad: XInputGamepad,
}

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryA(lp_lib_file_name: *const c_char) -> HModule;
    fn GetProcAddress(h_module: HModule, lp_proc_name: *const c_char) -> FarProc;
}

unsafe fn load_xinput_fn() -> Option<(XInputGetStateFn, bool)> {
    let candidates: [&[u8]; 3] = [
        b"xinput1_4.dll\0",
        b"xinput1_3.dll\0",
        b"xinput9_1_0.dll\0",
    ];
    for dll in candidates {
        let module = LoadLibraryA(dll.as_ptr() as *const c_char);
        if module.is_null() {
            continue;
        }
        // 优先尝试 XInputGetStateEx (ordinal 100)，可读取 Xbox Guide 西瓜键
        let ex_proc = GetProcAddress(module, 100usize as *const c_char);
        if !ex_proc.is_null() {
            let func: XInputGetStateFn = std::mem::transmute(ex_proc);
            return Some((func, true));
        }
        let std_proc = GetProcAddress(module, b"XInputGetState\0".as_ptr() as *const c_char);
        if !std_proc.is_null() {
            let func: XInputGetStateFn = std::mem::transmute(std_proc);
            return Some((func, false));
        }
    }
    None
}

fn normalize_thumb(val: i16, invert: bool) -> f32 {
    let norm = if val >= 0 {
        val as f32 / 32767.0
    } else {
        val as f32 / 32768.0
    };
    let v = if invert { -norm } else { norm };
    v.clamp(-1.0, 1.0)
}

fn gamepad_to_snapshot(slot: u32, gp: &XInputGamepad, has_guide: bool) -> RawGamepadSnapshot {
    let mut buttons = HashSet::new();
    let b = gp.w_buttons;

    if b & XINPUT_GAMEPAD_A != 0 {
        buttons.insert(ControlId::A);
    }
    if b & XINPUT_GAMEPAD_B != 0 {
        buttons.insert(ControlId::B);
    }
    if b & XINPUT_GAMEPAD_X != 0 {
        buttons.insert(ControlId::X);
    }
    if b & XINPUT_GAMEPAD_Y != 0 {
        buttons.insert(ControlId::Y);
    }
    if b & XINPUT_GAMEPAD_LEFT_SHOULDER != 0 {
        buttons.insert(ControlId::Lb);
    }
    if b & XINPUT_GAMEPAD_RIGHT_SHOULDER != 0 {
        buttons.insert(ControlId::Rb);
    }
    if b & XINPUT_GAMEPAD_BACK != 0 {
        buttons.insert(ControlId::View);
    }
    if b & XINPUT_GAMEPAD_START != 0 {
        buttons.insert(ControlId::Menu);
    }
    if b & XINPUT_GAMEPAD_LEFT_THUMB != 0 {
        buttons.insert(ControlId::L3);
    }
    if b & XINPUT_GAMEPAD_RIGHT_THUMB != 0 {
        buttons.insert(ControlId::R3);
    }
    if b & XINPUT_GAMEPAD_DPAD_UP != 0 {
        buttons.insert(ControlId::DpadUp);
    }
    if b & XINPUT_GAMEPAD_DPAD_DOWN != 0 {
        buttons.insert(ControlId::DpadDown);
    }
    if b & XINPUT_GAMEPAD_DPAD_LEFT != 0 {
        buttons.insert(ControlId::DpadLeft);
    }
    if b & XINPUT_GAMEPAD_DPAD_RIGHT != 0 {
        buttons.insert(ControlId::DpadRight);
    }
    if has_guide && (b & XINPUT_GAMEPAD_GUIDE != 0) {
        buttons.insert(ControlId::Home);
    }

    RawGamepadSnapshot {
        controller: ControllerInfo {
            connected: true,
            name: format!("XInput Controller #{}", slot + 1),
            vendor_id: 0x045E,
            product_id: 0x028E,
            transport: "XInput".to_string(),
        },
        digital_buttons: buttons,
        // 注意：XInput Y 轴向上为正，统一转换为与前端 SVG 一致的“向上为负、向下为正”
        left_stick: [
            normalize_thumb(gp.s_thumb_lx, false),
            normalize_thumb(gp.s_thumb_ly, true),
        ],
        right_stick: [
            normalize_thumb(gp.s_thumb_rx, false),
            normalize_thumb(gp.s_thumb_ry, true),
        ],
        left_trigger: (gp.b_left_trigger as f32 / 255.0).clamp(0.0, 1.0),
        right_trigger: (gp.b_right_trigger as f32 / 255.0).clamp(0.0, 1.0),
    }
}

pub fn start_xinput_listener<F>(on_snapshot: F)
where
    F: Fn(RawGamepadSnapshot) + Send + Sync + 'static,
{
    thread::Builder::new()
        .name("ds-keymap-windows-xinput".to_string())
        .spawn(move || {
            let Some((get_state, has_guide)) = (unsafe { load_xinput_fn() }) else {
                return;
            };

            let mut active_slot: Option<u32> = None;
            let mut last_gp: Option<XInputGamepad> = None;

            loop {
                if let Some(slot) = active_slot {
                    let mut st = XInputState::default();
                    let ret = unsafe { get_state(slot, &mut st) };
                    if ret == ERROR_SUCCESS {
                        if last_gp != Some(st.gamepad) {
                            last_gp = Some(st.gamepad);
                            on_snapshot(gamepad_to_snapshot(slot, &st.gamepad, has_guide));
                        }
                        thread::sleep(Duration::from_millis(8));
                    } else {
                        // 当前手柄已断开：立即通知上层清空状态并释放挂起按键
                        active_slot = None;
                        last_gp = None;
                        on_snapshot(RawGamepadSnapshot::default());
                        thread::sleep(Duration::from_millis(250));
                    }
                } else {
                    let mut found = None;
                    for slot in 0..4u32 {
                        let mut st = XInputState::default();
                        let ret = unsafe { get_state(slot, &mut st) };
                        if ret == ERROR_SUCCESS {
                            found = Some((slot, st.gamepad));
                            break;
                        }
                    }
                    if let Some((slot, gp)) = found {
                        active_slot = Some(slot);
                        last_gp = Some(gp);
                        on_snapshot(gamepad_to_snapshot(slot, &gp, has_guide));
                        thread::sleep(Duration::from_millis(8));
                    } else {
                        thread::sleep(Duration::from_millis(300));
                    }
                }
            }
        })
        .ok();
}
