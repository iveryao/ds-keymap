//! Windows 平台适配层（预留骨架，待 Windows x64 / ARM64 真机实测）
//!
//! 规划实现范围：
//! - 输入协议层：按平台抽象对接 XInput / DirectInput / Raw HID / GameInput；
//! - 输出模拟层：优先使用免驱系统 API `SendInput` 注入全局键鼠事件；
//!   若后续扩展虚拟手柄驱动（如 ViGEm），须明确触发条件、管理员权限提示与完整卸载步骤。
//!
//! 注意：本模块尚未在真实 Windows 设备上进行实测，遵循项目规范明确标注为「待测」。

use crate::core::mapper::RawGamepadSnapshot;
use crate::models::{KeyBinding, PermissionStatus};
use crate::platform::KeyOutputBackend;

pub struct WindowsKeyOutput;

impl WindowsKeyOutput {
    pub fn new() -> Self {
        Self
    }
}

impl KeyOutputBackend for WindowsKeyOutput {
    fn key_down(&mut self, _binding: &KeyBinding) {
        // TODO(Windows x64/ARM64 待实测): 对接 Win32 SendInput KEYBDINPUT 按下事件
    }

    fn key_up(&mut self, _binding: &KeyBinding) {
        // TODO(Windows x64/ARM64 待实测): 对接 Win32 SendInput KEYBDINPUT 抬起事件
    }

    fn release_all_modifiers(&mut self) {
        // TODO(Windows x64/ARM64 待实测): 释放所有挂起的修饰键
    }
}

pub fn check_permissions() -> PermissionStatus {
    PermissionStatus {
        accessibility_granted: true,
        platform: format!("windows-{}", std::env::consts::ARCH),
        hint: "Windows 平台适配器处于分层预留阶段（待真机实测）：普通窗口通过 SendInput 无需管理员权限，若目标为管理员权限窗口则需按需说明提权条件。".to_string(),
    }
}

pub fn open_permission_settings() -> Result<(), String> {
    Ok(())
}

pub fn start_gamepad_listener<F>(_on_snapshot: F)
where
    F: Fn(RawGamepadSnapshot) + Send + Sync + 'static,
{
    // TODO(Windows x64/ARM64 待实测): 接入 XInput / DirectInput / HID / GameInput 监听线程
}
