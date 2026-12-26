use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlId {
    A,
    B,
    X,
    Y,
    Lb,
    Rb,
    Lt,
    Rt,
    View,
    Menu,
    Home,
    L3,
    R3,
    DpadUp,
    DpadDown,
    DpadLeft,
    DpadRight,
    LsUp,
    LsDown,
    LsLeft,
    LsRight,
    RsUp,
    RsDown,
    RsLeft,
    RsRight,
    BackLeft,
    BackRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Modifier {
    Meta,
    Ctrl,
    Alt,
    Shift,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepAction {
    Tap,
    Down,
    Up,
}

fn default_step_action() -> StepAction {
    StepAction::Tap
}

fn default_tap_hold_ms() -> u32 {
    35
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MacroStep {
    Key {
        key: String,
        #[serde(default)]
        modifiers: Vec<Modifier>,
        label: String,
        #[serde(default = "default_step_action")]
        action: StepAction,
        #[serde(default = "default_tap_hold_ms")]
        hold_ms: u32,
    },
    Delay {
        ms: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyBinding {
    pub key: String,
    #[serde(default)]
    pub modifiers: Vec<Modifier>,
    pub label: String,
    #[serde(default)]
    pub sequence: Vec<MacroStep>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MappingProfile {
    pub id: String,
    pub name: String,
    #[serde(default = "default_deadzone")]
    pub deadzone: f32,
    #[serde(default = "default_trigger_threshold")]
    pub trigger_threshold: f32,
    #[serde(default)]
    pub block_native_input: bool,
    #[serde(default)]
    pub bindings: HashMap<ControlId, KeyBinding>,
    #[serde(default)]
    pub updated_at: u64,
}

pub fn default_deadzone() -> f32 {
    0.35
}

pub fn default_trigger_threshold() -> f32 {
    0.25
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfilesStore {
    pub schema_version: u32,
    pub active_profile_id: String,
    pub profiles: Vec<MappingProfile>,
    /// 背键（BackLeft / BackRight）自定义触发暗号（例如 [View, L3]），跨配置全局生效
    #[serde(default)]
    pub back_triggers: HashMap<ControlId, Vec<ControlId>>,
    /// 标记是否已初始化默认背键暗号，避免用户手动清空后被重新写回
    #[serde(default)]
    pub back_triggers_initialized: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerInfo {
    pub connected: bool,
    pub name: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub transport: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveControllerState {
    pub controller: ControllerInfo,
    pub pressed: Vec<ControlId>,
    pub left_stick: [f32; 2],
    pub right_stick: [f32; 2],
    pub left_trigger: f32,
    pub right_trigger: f32,
    pub mapping_active: bool,
    pub last_triggered: Option<ControlId>,
    #[serde(default)]
    pub newly_pressed: Vec<ControlId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionStatus {
    pub accessibility_granted: bool,
    pub platform: String,
    pub hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntry {
    pub timestamp: u64,
    pub module: String,
    pub level: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub has_update: bool,
    pub release_url: String,
    pub release_notes: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapPayload {
    pub app_version: String,
    pub store: ProfilesStore,
    pub mapping_active: bool,
    pub permission: PermissionStatus,
    pub live_state: LiveControllerState,
    pub data_dir: String,
}
