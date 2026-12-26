//! Windows 平台适配层（优先兼容 Windows x64，预留 Windows ARM64 兼容评估）
//!
//! 当前实现：
//! - 输入协议层（`gamepad.rs`）：通过动态加载系统自带 `xinput1_4.dll` / `xinput9_1_0.dll` 读取 Xbox / XInput 手柄
//!   （支持含 Guide 西瓜键的 `XInputGetStateEx`，失败自动降级标准 `XInputGetState`），并为 DirectInput / Raw HID / GameInput 预留扩展点；
//! - 输出模拟层（`input_sim.rs`）：基于免驱 Win32 `SendInput` 注入全局键盘按键、修饰组合键与鼠标左/右/中键；
//! - 权限策略：不静默提权、不安装虚拟驱动；普通软件与大多数游戏免管理员权限生效，仅目标窗口以管理员身份运行时需用户主动按提示提权。
//!
//! 状态标注：当前代码待 Windows x64 / ARM64 真机实测验证，未实测前不宣称已全部通过。

pub mod gamepad;
pub mod input_sim;

use crate::core::mapper::RawGamepadSnapshot;
use crate::models::PermissionStatus;

pub use input_sim::WindowsKeyOutput;

pub fn check_permissions() -> PermissionStatus {
    PermissionStatus {
        accessibility_granted: true,
        platform: format!("windows-{}", std::env::consts::ARCH),
        hint: "Windows 端默认免驱免管理员权限即可向普通软件发送键鼠映射；若目标游戏以“管理员身份”运行，可右键以管理员身份运行大帅映射（Windows x64 待真机实测）。".to_string(),
    }
}

pub fn open_permission_settings() -> Result<(), String> {
    Ok(())
}

pub fn start_gamepad_listener<F>(on_snapshot: F)
where
    F: Fn(RawGamepadSnapshot) + Send + Sync + 'static,
{
    gamepad::start_xinput_listener(on_snapshot);
}
