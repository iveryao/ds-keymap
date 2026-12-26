use crate::models::PermissionStatus;
use std::ffi::c_void;
use std::process::Command;
use std::ptr;

type CFTypeRef = *const c_void;
type CFDictionaryRef = *const c_void;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    static kAXTrustedCheckOptionPrompt: CFTypeRef;
    fn AXIsProcessTrusted() -> u8;
    fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> u8;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFBooleanTrue: CFTypeRef;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
    fn CFDictionaryCreate(
        allocator: CFTypeRef,
        keys: *const CFTypeRef,
        values: *const CFTypeRef,
        num_values: isize,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> CFDictionaryRef;
    fn CFRelease(cf: CFTypeRef);
}

pub fn is_accessibility_granted() -> bool {
    unsafe { AXIsProcessTrusted() != 0 }
}

pub fn check_permissions() -> PermissionStatus {
    let granted = is_accessibility_granted();
    let hint = if granted {
        "已获得 macOS 辅助功能权限，可全局向任意软件发送键鼠映射。".to_string()
    } else {
        "尚未授予 macOS「辅助功能」权限：若只需控制某几个游戏/软件，弹窗中可直接点蓝色「选取 App」避开“覆盖系统保护”；若要全局所有软件生效再点覆盖。".to_string()
    };

    PermissionStatus {
        accessibility_granted: granted,
        platform: format!("macos-{}", std::env::consts::ARCH),
        hint,
    }
}

pub fn open_accessibility_settings() -> Result<(), String> {
    // 先调用苹果标准授权提示接口，再打开辅助功能面板
    unsafe {
        let keys = [kAXTrustedCheckOptionPrompt];
        let vals = [kCFBooleanTrue];
        let dict = CFDictionaryCreate(
            ptr::null(),
            keys.as_ptr(),
            vals.as_ptr(),
            1,
            &kCFTypeDictionaryKeyCallBacks,
            &kCFTypeDictionaryValueCallBacks,
        );
        if !dict.is_null() {
            let _ = AXIsProcessTrustedWithOptions(dict);
            CFRelease(dict);
        }
    }
    Command::new("open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
        .spawn()
        .map_err(|e| format!("无法打开系统辅助功能设置: {e}"))?;
    Ok(())
}
