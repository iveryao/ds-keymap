use crate::core::mapper::RawGamepadSnapshot;
use crate::models::{KeyBinding, PermissionStatus};

#[cfg(target_os = "macos")]
pub mod macos;

#[cfg(target_os = "windows")]
pub mod windows;

pub trait KeyOutputBackend: Send {
    fn key_down(&mut self, binding: &KeyBinding);
    fn key_up(&mut self, binding: &KeyBinding);
    fn release_all_modifiers(&mut self);
}

pub fn create_key_output_backend() -> Box<dyn KeyOutputBackend> {
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::input_sim::MacOsKeyOutput::new())
    }
    #[cfg(target_os = "windows")]
    {
        Box::new(windows::WindowsKeyOutput::new())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Box::new(FallbackKeyOutput)
    }
}

pub fn check_permissions() -> PermissionStatus {
    #[cfg(target_os = "macos")]
    {
        macos::permission::check_permissions()
    }
    #[cfg(target_os = "windows")]
    {
        windows::check_permissions()
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        PermissionStatus {
            accessibility_granted: false,
            platform: std::env::consts::OS.to_string(),
            hint: "当前操作系统尚未实现原生全局键鼠模拟层".to_string(),
        }
    }
}

pub fn open_permission_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        macos::permission::open_accessibility_settings()
    }
    #[cfg(target_os = "windows")]
    {
        windows::open_permission_settings()
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Err("当前平台不支持自动打开权限设置".to_string())
    }
}

pub fn start_gamepad_listener<F>(on_snapshot: F) -> Box<dyn GamepadControllerControl>
where
    F: Fn(RawGamepadSnapshot) + Send + Sync + 'static,
{
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::hid::start_hid_listener(on_snapshot))
    }
    #[cfg(target_os = "windows")]
    {
        windows::start_gamepad_listener(on_snapshot);
        Box::new(NoopControllerControl)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = on_snapshot;
        Box::new(NoopControllerControl)
    }
}

pub trait GamepadControllerControl: Send + Sync {
    /// 尝试切换是否独占拦截手柄原生输入（用于让设为空的功能键彻底失效）
    /// 返回 Ok(true) 表示当前已处于独占拦截状态；Ok(false) 表示普通非独占共存模式
    fn set_exclusive(&self, exclusive: bool) -> Result<bool, String>;
}

#[cfg(not(target_os = "macos"))]
struct NoopControllerControl;

#[cfg(not(target_os = "macos"))]
impl GamepadControllerControl for NoopControllerControl {
    fn set_exclusive(&self, _exclusive: bool) -> Result<bool, String> {
        Ok(false)
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
struct FallbackKeyOutput;

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
impl KeyOutputBackend for FallbackKeyOutput {
    fn key_down(&mut self, _binding: &KeyBinding) {}
    fn key_up(&mut self, _binding: &KeyBinding) {}
    fn release_all_modifiers(&mut self) {}
}
