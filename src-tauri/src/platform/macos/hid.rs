use crate::core::mapper::RawGamepadSnapshot;
use crate::models::{ControlId, ControllerInfo};
use crate::platform::GamepadControllerControl;
use std::collections::HashSet;
use std::ffi::{c_char, c_void, CStr, CString};
use std::ptr;
use std::sync::mpsc;
use std::thread;

type CFAllocatorRef = *const c_void;
type CFTypeRef = *const c_void;
type CFStringRef = *const c_void;
type CFNumberRef = *const c_void;
type CFDictionaryRef = *const c_void;
type CFArrayRef = *const c_void;
type CFRunLoopRef = *mut c_void;

type IOHIDManagerRef = *mut c_void;
type IOHIDDeviceRef = *mut c_void;
type IOHIDValueRef = *mut c_void;
type IOHIDElementRef = *mut c_void;
type IOReturn = i32;

const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
const K_CF_NUMBER_SINT32_TYPE: isize = 3;
const K_IO_HID_OPTIONS_TYPE_NONE: u32 = 0;
const K_IO_HID_OPTIONS_TYPE_SEIZE_DEVICE: u32 = 1;

const USAGE_PAGE_GENERIC_DESKTOP: i32 = 0x01;
const USAGE_GD_JOYSTICK: i32 = 0x04;
const USAGE_GD_GAMEPAD: i32 = 0x05;

const VENDOR_MICROSOFT: u16 = 0x045E;
const PRODUCT_XBOX_ONE_S_BT_OLD: u16 = 0x02E0;

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFRunLoopDefaultMode: CFStringRef;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
    static kCFTypeArrayCallBacks: c_void;

    fn CFRelease(cf: CFTypeRef);
    fn CFStringCreateWithCString(
        alloc: CFAllocatorRef,
        c_str: *const c_char,
        encoding: u32,
    ) -> CFStringRef;
    fn CFStringGetCString(
        the_string: CFStringRef,
        buffer: *mut c_char,
        buffer_size: isize,
        encoding: u32,
    ) -> u8;
    fn CFNumberCreate(
        alloc: CFAllocatorRef,
        the_type: isize,
        value_ptr: *const c_void,
    ) -> CFNumberRef;
    fn CFNumberGetValue(
        number: CFNumberRef,
        the_type: isize,
        value_ptr: *mut c_void,
    ) -> u8;
    fn CFDictionaryCreate(
        alloc: CFAllocatorRef,
        keys: *const CFTypeRef,
        values: *const CFTypeRef,
        num_values: isize,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> CFDictionaryRef;
    fn CFArrayCreate(
        alloc: CFAllocatorRef,
        values: *const CFTypeRef,
        num_values: isize,
        callbacks: *const c_void,
    ) -> CFArrayRef;
    fn CFRunLoopGetCurrent() -> CFRunLoopRef;
    fn CFRunLoopRunInMode(
        mode: CFStringRef,
        seconds: f64,
        return_after_source_handled: u8,
    ) -> i32;
}

type IOHIDDeviceCallback = extern "C" fn(
    context: *mut c_void,
    result: IOReturn,
    sender: *mut c_void,
    device: IOHIDDeviceRef,
);

type IOHIDValueCallback = extern "C" fn(
    context: *mut c_void,
    result: IOReturn,
    sender: *mut c_void,
    value: IOHIDValueRef,
);

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOHIDManagerCreate(allocator: CFAllocatorRef, options: u32) -> IOHIDManagerRef;
    fn IOHIDManagerSetDeviceMatchingMultiple(manager: IOHIDManagerRef, multiple: CFArrayRef);
    fn IOHIDManagerRegisterDeviceMatchingCallback(
        manager: IOHIDManagerRef,
        callback: IOHIDDeviceCallback,
        context: *mut c_void,
    );
    fn IOHIDManagerRegisterDeviceRemovalCallback(
        manager: IOHIDManagerRef,
        callback: IOHIDDeviceCallback,
        context: *mut c_void,
    );
    fn IOHIDManagerRegisterInputValueCallback(
        manager: IOHIDManagerRef,
        callback: IOHIDValueCallback,
        context: *mut c_void,
    );
    fn IOHIDManagerScheduleWithRunLoop(
        manager: IOHIDManagerRef,
        run_loop: CFRunLoopRef,
        run_loop_mode: CFStringRef,
    );
    fn IOHIDManagerOpen(manager: IOHIDManagerRef, options: u32) -> IOReturn;
    fn IOHIDManagerClose(manager: IOHIDManagerRef, options: u32) -> IOReturn;
    fn IOHIDDeviceGetProperty(device: IOHIDDeviceRef, key: CFStringRef) -> CFTypeRef;
    fn IOHIDValueGetElement(value: IOHIDValueRef) -> IOHIDElementRef;
    fn IOHIDValueGetIntegerValue(value: IOHIDValueRef) -> isize;
    fn IOHIDElementGetDevice(element: IOHIDElementRef) -> IOHIDDeviceRef;
    fn IOHIDElementGetUsagePage(element: IOHIDElementRef) -> u32;
    fn IOHIDElementGetUsage(element: IOHIDElementRef) -> u32;
    fn IOHIDElementGetLogicalMin(element: IOHIDElementRef) -> isize;
    fn IOHIDElementGetLogicalMax(element: IOHIDElementRef) -> isize;
}

struct HidContext {
    active_device: IOHIDDeviceRef,
    snapshot: RawGamepadSnapshot,
    on_snapshot: Box<dyn Fn(RawGamepadSnapshot) + Send + Sync + 'static>,
}

type ExclusiveCmd = (bool, mpsc::Sender<Result<bool, String>>);

pub struct MacOsHidControl {
    cmd_tx: mpsc::Sender<ExclusiveCmd>,
}

impl GamepadControllerControl for MacOsHidControl {
    fn set_exclusive(&self, exclusive: bool) -> Result<bool, String> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.cmd_tx
            .send((exclusive, reply_tx))
            .map_err(|_| "手柄监听线程未就绪".to_string())?;
        reply_rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .map_err(|_| "切换手柄独占拦截超时".to_string())?
    }
}

pub fn start_hid_listener<F>(on_snapshot: F) -> MacOsHidControl
where
    F: Fn(RawGamepadSnapshot) + Send + Sync + 'static,
{
    let (cmd_tx, cmd_rx) = mpsc::channel::<ExclusiveCmd>();

    thread::Builder::new()
        .name("ds-keymap-macos-hid".to_string())
        .spawn(move || unsafe {
            let manager = IOHIDManagerCreate(ptr::null(), K_IO_HID_OPTIONS_TYPE_NONE);
            if manager.is_null() {
                return;
            }

            let matching_array = create_matching_array();
            IOHIDManagerSetDeviceMatchingMultiple(manager, matching_array);
            CFRelease(matching_array as CFTypeRef);

            let ctx = Box::into_raw(Box::new(HidContext {
                active_device: ptr::null_mut(),
                snapshot: RawGamepadSnapshot::default(),
                on_snapshot: Box::new(on_snapshot),
            }));

            IOHIDManagerRegisterDeviceMatchingCallback(
                manager,
                on_device_matched,
                ctx as *mut c_void,
            );
            IOHIDManagerRegisterDeviceRemovalCallback(
                manager,
                on_device_removed,
                ctx as *mut c_void,
            );
            IOHIDManagerRegisterInputValueCallback(manager, on_input_value, ctx as *mut c_void);

            let run_loop = CFRunLoopGetCurrent();
            IOHIDManagerScheduleWithRunLoop(manager, run_loop, kCFRunLoopDefaultMode);
            let _ = IOHIDManagerOpen(manager, K_IO_HID_OPTIONS_TYPE_NONE);

            let mut current_exclusive = false;
            loop {
                CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.05, 0);
                while let Ok((want_exclusive, reply_tx)) = cmd_rx.try_recv() {
                    if want_exclusive == current_exclusive {
                        let _ = reply_tx.send(Ok(current_exclusive));
                        continue;
                    }
                    let _ = IOHIDManagerClose(manager, K_IO_HID_OPTIONS_TYPE_NONE);
                    let target_opt = if want_exclusive {
                        K_IO_HID_OPTIONS_TYPE_SEIZE_DEVICE
                    } else {
                        K_IO_HID_OPTIONS_TYPE_NONE
                    };
                    let ret = IOHIDManagerOpen(manager, target_opt);
                    if ret == 0 {
                        current_exclusive = want_exclusive;
                        let _ = reply_tx.send(Ok(current_exclusive));
                    } else {
                        // 独占失败时优雅降级回非独占模式，确保手柄仍可正常读取
                        let _ = IOHIDManagerOpen(manager, K_IO_HID_OPTIONS_TYPE_NONE);
                        current_exclusive = false;
                        let _ = reply_tx.send(Err(format!(
                            "系统未允许独占拦截手柄原生信号（代码 0x{:X}），已自动回退普通共存模式；如仍需拦截，可在系统设置「输入监控」中允许大帅映射。",
                            ret
                        )));
                    }
                }
            }
        })
        .ok();

    MacOsHidControl { cmd_tx }
}

unsafe fn create_cf_string(s: &str) -> CFStringRef {
    let cstr = CString::new(s).unwrap();
    CFStringCreateWithCString(ptr::null(), cstr.as_ptr(), K_CF_STRING_ENCODING_UTF8)
}

unsafe fn create_matching_dict(usage_page: i32, usage: i32) -> CFDictionaryRef {
    let k_page = create_cf_string("DeviceUsagePage");
    let k_usage = create_cf_string("DeviceUsage");
    let v_page = CFNumberCreate(
        ptr::null(),
        K_CF_NUMBER_SINT32_TYPE,
        &usage_page as *const i32 as *const c_void,
    );
    let v_usage = CFNumberCreate(
        ptr::null(),
        K_CF_NUMBER_SINT32_TYPE,
        &usage as *const i32 as *const c_void,
    );

    let keys = [k_page as CFTypeRef, k_usage as CFTypeRef];
    let vals = [v_page as CFTypeRef, v_usage as CFTypeRef];
    let dict = CFDictionaryCreate(
        ptr::null(),
        keys.as_ptr(),
        vals.as_ptr(),
        2,
        &kCFTypeDictionaryKeyCallBacks,
        &kCFTypeDictionaryValueCallBacks,
    );

    CFRelease(k_page as CFTypeRef);
    CFRelease(k_usage as CFTypeRef);
    CFRelease(v_page as CFTypeRef);
    CFRelease(v_usage as CFTypeRef);
    dict
}

unsafe fn create_matching_array() -> CFArrayRef {
    let d_gamepad = create_matching_dict(USAGE_PAGE_GENERIC_DESKTOP, USAGE_GD_GAMEPAD);
    let d_joystick = create_matching_dict(USAGE_PAGE_GENERIC_DESKTOP, USAGE_GD_JOYSTICK);
    let vals = [d_gamepad as CFTypeRef, d_joystick as CFTypeRef];
    let arr = CFArrayCreate(ptr::null(), vals.as_ptr(), 2, &kCFTypeArrayCallBacks);
    CFRelease(d_gamepad as CFTypeRef);
    CFRelease(d_joystick as CFTypeRef);
    arr
}

unsafe fn get_device_string_prop(device: IOHIDDeviceRef, key: &str) -> Option<String> {
    let cf_key = create_cf_string(key);
    let val = IOHIDDeviceGetProperty(device, cf_key);
    CFRelease(cf_key as CFTypeRef);
    if val.is_null() {
        return None;
    }
    let mut buf = [0i8; 256];
    let ok = CFStringGetCString(
        val as CFStringRef,
        buf.as_mut_ptr(),
        buf.len() as isize,
        K_CF_STRING_ENCODING_UTF8,
    );
    if ok != 0 {
        let s = CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned();
        if !s.is_empty() {
            return Some(s);
        }
    }
    None
}

unsafe fn get_device_u16_prop(device: IOHIDDeviceRef, key: &str) -> u16 {
    let cf_key = create_cf_string(key);
    let val = IOHIDDeviceGetProperty(device, cf_key);
    CFRelease(cf_key as CFTypeRef);
    if val.is_null() {
        return 0;
    }
    let mut num: i32 = 0;
    if CFNumberGetValue(
        val as CFNumberRef,
        K_CF_NUMBER_SINT32_TYPE,
        &mut num as *mut i32 as *mut c_void,
    ) != 0
    {
        return num.clamp(0, u16::MAX as i32) as u16;
    }
    0
}

extern "C" fn on_device_matched(
    context: *mut c_void,
    _result: IOReturn,
    _sender: *mut c_void,
    device: IOHIDDeviceRef,
) {
    if context.is_null() || device.is_null() {
        return;
    }
    unsafe {
        let ctx = &mut *(context as *mut HidContext);
        let name = get_device_string_prop(device, "Product")
            .unwrap_or_else(|| "HID Gamepad".to_string());
        let transport = get_device_string_prop(device, "Transport")
            .unwrap_or_else(|| "Unknown".to_string());
        let vendor_id = get_device_u16_prop(device, "VendorID");
        let product_id = get_device_u16_prop(device, "ProductID");

        ctx.active_device = device;
        ctx.snapshot = RawGamepadSnapshot {
            controller: ControllerInfo {
                connected: true,
                name,
                vendor_id,
                product_id,
                transport,
            },
            digital_buttons: HashSet::new(),
            left_stick: [0.0, 0.0],
            right_stick: [0.0, 0.0],
            left_trigger: 0.0,
            right_trigger: 0.0,
        };
        (ctx.on_snapshot)(ctx.snapshot.clone());
    }
}

extern "C" fn on_device_removed(
    context: *mut c_void,
    _result: IOReturn,
    _sender: *mut c_void,
    device: IOHIDDeviceRef,
) {
    if context.is_null() {
        return;
    }
    unsafe {
        let ctx = &mut *(context as *mut HidContext);
        if ctx.active_device == device || ctx.active_device.is_null() {
            ctx.active_device = ptr::null_mut();
            ctx.snapshot = RawGamepadSnapshot::default();
            (ctx.on_snapshot)(ctx.snapshot.clone());
        }
    }
}

extern "C" fn on_input_value(
    context: *mut c_void,
    _result: IOReturn,
    _sender: *mut c_void,
    value: IOHIDValueRef,
) {
    if context.is_null() || value.is_null() {
        return;
    }
    unsafe {
        let ctx = &mut *(context as *mut HidContext);
        let elem = IOHIDValueGetElement(value);
        if elem.is_null() {
            return;
        }
        let dev = IOHIDElementGetDevice(elem);
        if !ctx.active_device.is_null() && dev != ctx.active_device {
            return;
        }

        let usage_page = IOHIDElementGetUsagePage(elem);
        let usage = IOHIDElementGetUsage(elem);
        let raw_val = IOHIDValueGetIntegerValue(value);
        let lmin = IOHIDElementGetLogicalMin(elem);
        let lmax = IOHIDElementGetLogicalMax(elem);

        let vid = ctx.snapshot.controller.vendor_id;
        let pid = ctx.snapshot.controller.product_id;

        let changed = match usage_page {
            0x01 => handle_generic_desktop(&mut ctx.snapshot, usage, raw_val, lmin, lmax),
            0x09 => handle_button_page(&mut ctx.snapshot, vid, pid, usage, raw_val != 0),
            0x0C => handle_consumer_page(&mut ctx.snapshot, usage, raw_val != 0),
            _ => false,
        };

        if changed {
            (ctx.on_snapshot)(ctx.snapshot.clone());
        }
    }
}

fn normalize_signed_axis(val: isize, lmin: isize, lmax: isize) -> f32 {
    if lmax <= lmin {
        return 0.0;
    }
    let ratio = (val - lmin) as f32 / (lmax - lmin) as f32;
    (ratio * 2.0 - 1.0).clamp(-1.0, 1.0)
}

fn normalize_unsigned_axis(val: isize, lmin: isize, lmax: isize) -> f32 {
    if lmax <= lmin {
        return 0.0;
    }
    ((val - lmin) as f32 / (lmax - lmin) as f32).clamp(0.0, 1.0)
}

fn handle_generic_desktop(
    snap: &mut RawGamepadSnapshot,
    usage: u32,
    raw_val: isize,
    lmin: isize,
    lmax: isize,
) -> bool {
    match usage {
        0x30 => {
            snap.left_stick[0] = normalize_signed_axis(raw_val, lmin, lmax);
            true
        }
        0x31 => {
            snap.left_stick[1] = normalize_signed_axis(raw_val, lmin, lmax);
            true
        }
        0x32 => {
            // Left Trigger on Xbox BT (0x02E0 uses Z=0x32, Rz=0x35)
            snap.left_trigger = normalize_unsigned_axis(raw_val, lmin, lmax);
            true
        }
        0x33 => {
            snap.right_stick[0] = normalize_signed_axis(raw_val, lmin, lmax);
            true
        }
        0x34 => {
            snap.right_stick[1] = normalize_signed_axis(raw_val, lmin, lmax);
            true
        }
        0x35 => {
            snap.right_trigger = normalize_unsigned_axis(raw_val, lmin, lmax);
            true
        }
        0x39 => {
            // Hat Switch (D-Pad): handles both 1..8 (Xbox 0x02E0) and 0..7
            snap.digital_buttons.remove(&ControlId::DpadUp);
            snap.digital_buttons.remove(&ControlId::DpadDown);
            snap.digital_buttons.remove(&ControlId::DpadLeft);
            snap.digital_buttons.remove(&ControlId::DpadRight);

            if raw_val >= lmin && raw_val <= lmax {
                let dir = raw_val - lmin;
                match dir {
                    0 => {
                        snap.digital_buttons.insert(ControlId::DpadUp);
                    }
                    1 => {
                        snap.digital_buttons.insert(ControlId::DpadUp);
                        snap.digital_buttons.insert(ControlId::DpadRight);
                    }
                    2 => {
                        snap.digital_buttons.insert(ControlId::DpadRight);
                    }
                    3 => {
                        snap.digital_buttons.insert(ControlId::DpadDown);
                        snap.digital_buttons.insert(ControlId::DpadRight);
                    }
                    4 => {
                        snap.digital_buttons.insert(ControlId::DpadDown);
                    }
                    5 => {
                        snap.digital_buttons.insert(ControlId::DpadDown);
                        snap.digital_buttons.insert(ControlId::DpadLeft);
                    }
                    6 => {
                        snap.digital_buttons.insert(ControlId::DpadLeft);
                    }
                    7 => {
                        snap.digital_buttons.insert(ControlId::DpadUp);
                        snap.digital_buttons.insert(ControlId::DpadLeft);
                    }
                    _ => {}
                }
            }
            true
        }
        0x85 => {
            // System Main Menu: Xbox Guide (Home) button on PID 0x02E0 ReportID=2
            set_button(&mut snap.digital_buttons, ControlId::Home, raw_val != 0);
            true
        }
        _ => false,
    }
}

fn handle_button_page(
    snap: &mut RawGamepadSnapshot,
    vid: u16,
    pid: u16,
    usage: u32,
    pressed: bool,
) -> bool {
    let is_newer_xbox_15btn = vid == VENDOR_MICROSOFT
        && pid != PRODUCT_XBOX_ONE_S_BT_OLD
        && matches!(pid, 0x02FD | 0x0B13 | 0x0B20 | 0x0B22);

    let ctrl = if is_newer_xbox_15btn {
        match usage {
            1 => Some(ControlId::A),
            2 => Some(ControlId::B),
            4 => Some(ControlId::X),
            5 => Some(ControlId::Y),
            7 => Some(ControlId::Lb),
            8 => Some(ControlId::Rb),
            12 => Some(ControlId::Menu),
            14 => Some(ControlId::L3),
            15 => Some(ControlId::R3),
            16 => Some(ControlId::BackLeft),
            17 => Some(ControlId::BackRight),
            _ => None,
        }
    } else {
        // Xbox One S Bluetooth (PID 0x02E0, firmware 1.1.11) & standard HID layout (+扩展背键位 11/12)
        match usage {
            1 => Some(ControlId::A),
            2 => Some(ControlId::B),
            3 => Some(ControlId::X),
            4 => Some(ControlId::Y),
            5 => Some(ControlId::Lb),
            6 => Some(ControlId::Rb),
            7 => Some(ControlId::View),
            8 => Some(ControlId::Menu),
            9 => Some(ControlId::L3),
            10 => Some(ControlId::R3),
            11 => Some(ControlId::BackLeft),
            12 => Some(ControlId::BackRight),
            _ => None,
        }
    };

    if let Some(id) = ctrl {
        set_button(&mut snap.digital_buttons, id, pressed);
        true
    } else {
        false
    }
}

fn handle_consumer_page(snap: &mut RawGamepadSnapshot, usage: u32, pressed: bool) -> bool {
    let ctrl = match usage {
        0x0223 => Some(ControlId::Home),
        0x0224 => Some(ControlId::View),
        _ => None,
    };
    if let Some(id) = ctrl {
        set_button(&mut snap.digital_buttons, id, pressed);
        true
    } else {
        false
    }
}

fn set_button(set: &mut HashSet<ControlId>, id: ControlId, pressed: bool) {
    if pressed {
        set.insert(id);
    } else {
        set.remove(&id);
    }
}
