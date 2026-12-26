use crate::models::{
    default_deadzone, default_trigger_threshold, ControlId, KeyBinding, MacroStep, MappingProfile,
    ProfilesStore,
};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const SCHEMA_VERSION: u32 = 1;
const MAX_PROFILES_FILE_BYTES: u64 = 1_048_576; // 1 MiB limit
const MAX_PROFILE_COUNT: usize = 100;
const PROFILES_FILE_NAME: &str = "profiles.json";

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn resolve_data_dir(default_app_data_dir: PathBuf) -> PathBuf {
    if let Ok(override_dir) = std::env::var("DS_KEYMAP_DATA_DIR") {
        let trimmed = override_dir.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    default_app_data_dir
}

pub fn build_default_profile() -> MappingProfile {
    let mut bindings = HashMap::new();
    bindings.insert(
        ControlId::A,
        KeyBinding {
            key: "Space".into(),
            modifiers: vec![],
            label: "Space".into(),
            sequence: vec![],
        },
    );
    bindings.insert(
        ControlId::B,
        KeyBinding {
            key: "Escape".into(),
            modifiers: vec![],
            label: "Esc".into(),
            sequence: vec![],
        },
    );
    bindings.insert(
        ControlId::X,
        KeyBinding {
            key: "Enter".into(),
            modifiers: vec![],
            label: "Enter".into(),
            sequence: vec![],
        },
    );
    bindings.insert(
        ControlId::DpadUp,
        KeyBinding {
            key: "ArrowUp".into(),
            modifiers: vec![],
            label: "↑".into(),
            sequence: vec![],
        },
    );
    bindings.insert(
        ControlId::DpadDown,
        KeyBinding {
            key: "ArrowDown".into(),
            modifiers: vec![],
            label: "↓".into(),
            sequence: vec![],
        },
    );
    bindings.insert(
        ControlId::DpadLeft,
        KeyBinding {
            key: "ArrowLeft".into(),
            modifiers: vec![],
            label: "←".into(),
            sequence: vec![],
        },
    );
    bindings.insert(
        ControlId::DpadRight,
        KeyBinding {
            key: "ArrowRight".into(),
            modifiers: vec![],
            label: "→".into(),
            sequence: vec![],
        },
    );
    bindings.insert(
        ControlId::LsUp,
        KeyBinding {
            key: "KeyW".into(),
            modifiers: vec![],
            label: "W".into(),
            sequence: vec![],
        },
    );
    bindings.insert(
        ControlId::LsDown,
        KeyBinding {
            key: "KeyS".into(),
            modifiers: vec![],
            label: "S".into(),
            sequence: vec![],
        },
    );
    bindings.insert(
        ControlId::LsLeft,
        KeyBinding {
            key: "KeyA".into(),
            modifiers: vec![],
            label: "A".into(),
            sequence: vec![],
        },
    );
    bindings.insert(
        ControlId::LsRight,
        KeyBinding {
            key: "KeyD".into(),
            modifiers: vec![],
            label: "D".into(),
            sequence: vec![],
        },
    );

    MappingProfile {
        id: "default".to_string(),
        name: "默认配置".to_string(),
        deadzone: default_deadzone(),
        trigger_threshold: default_trigger_threshold(),
        block_native_input: false,
        bindings,
        updated_at: now_unix_secs(),
    }
}

pub fn default_back_triggers() -> HashMap<ControlId, Vec<ControlId>> {
    let mut map = HashMap::new();
    map.insert(ControlId::BackLeft, vec![ControlId::View, ControlId::L3]);
    map.insert(ControlId::BackRight, vec![ControlId::Menu, ControlId::R3]);
    map
}

pub fn build_default_store() -> ProfilesStore {
    let default_profile = build_default_profile();
    ProfilesStore {
        schema_version: SCHEMA_VERSION,
        active_profile_id: default_profile.id.clone(),
        profiles: vec![default_profile],
        back_triggers: default_back_triggers(),
        back_triggers_initialized: true,
    }
}

pub fn validate_store(store: &mut ProfilesStore) -> Result<(), String> {
    if store.schema_version != SCHEMA_VERSION {
        return Err(format!(
            "不支持的配置版本: {}（当前支持版本 {}）",
            store.schema_version, SCHEMA_VERSION
        ));
    }
    if store.profiles.is_empty() {
        return Err("至少需要保留一个配置文件".to_string());
    }
    if store.profiles.len() > MAX_PROFILE_COUNT {
        return Err(format!("配置文件数量超过上限 ({MAX_PROFILE_COUNT})"));
    }

    let mut seen_ids = std::collections::HashSet::new();
    for p in &mut store.profiles {
        p.id = p.id.trim().to_string();
        p.name = p.name.trim().to_string();
        if p.id.is_empty() || p.id.len() > 64 {
            return Err("配置文件 ID 无效".to_string());
        }
        if !seen_ids.insert(p.id.clone()) {
            return Err(format!("存在重复的配置文件 ID: {}", p.id));
        }
        if p.name.is_empty() || p.name.chars().count() > 40 {
            return Err("配置文件名称不能为空且不超过 40 字".to_string());
        }
        p.deadzone = p.deadzone.clamp(0.10, 0.85);
        p.trigger_threshold = p.trigger_threshold.clamp(0.05, 0.95);
        for binding in p.bindings.values_mut() {
            if binding.key.trim().is_empty() || binding.key.len() > 32 {
                return Err("存在无效的键盘键码".to_string());
            }
            if binding.label.chars().count() > 32 {
                return Err("按键标签长度超限".to_string());
            }
            if binding.sequence.len() > 100 {
                return Err("单个动作序列步骤数不能超过 100 步".to_string());
            }
            for step in &mut binding.sequence {
                match step {
                    MacroStep::Key {
                        key,
                        label,
                        hold_ms,
                        ..
                    } => {
                        if key.trim().is_empty() || key.len() > 32 {
                            return Err("动作序列中存在无效键码".to_string());
                        }
                        if label.chars().count() > 32 {
                            return Err("动作序列中标签长度超限".to_string());
                        }
                        *hold_ms = (*hold_ms).clamp(5, 5000);
                    }
                    MacroStep::Delay { ms } => {
                        *ms = (*ms).clamp(1, 60_000);
                    }
                }
            }
        }
    }

    if !store
        .profiles
        .iter()
        .any(|p| p.id == store.active_profile_id)
    {
        store.active_profile_id = store.profiles[0].id.clone();
    }

    // 校验背键触发暗号：只允许 BackLeft / BackRight，每组 1~4 个非背键按键
    store.back_triggers.retain(|k, chord| {
        matches!(k, ControlId::BackLeft | ControlId::BackRight)
            && !chord.is_empty()
            && chord.len() <= 4
            && chord
                .iter()
                .all(|c| !matches!(c, ControlId::BackLeft | ControlId::BackRight))
    });

    Ok(())
}

pub fn load_or_init_store(data_dir: &Path) -> Result<ProfilesStore, String> {
    fs::create_dir_all(data_dir).map_err(|e| format!("无法创建本地配置目录: {e}"))?;
    let file_path = data_dir.join(PROFILES_FILE_NAME);
    if !file_path.exists() {
        let store = build_default_store();
        save_store(data_dir, &store)?;
        return Ok(store);
    }

    let meta = fs::metadata(&file_path).map_err(|e| format!("读取配置文件信息失败: {e}"))?;
    if meta.len() > MAX_PROFILES_FILE_BYTES {
        return Err("配置文件体积超过 1MB 上限，已拒绝加载".to_string());
    }

    let raw = fs::read_to_string(&file_path).map_err(|e| format!("读取配置文件失败: {e}"))?;
    let mut store: ProfilesStore =
        serde_json::from_str(&raw).map_err(|e| format!("配置文件 JSON 格式无效: {e}"))?;
    let mut needs_save = false;
    if !store.back_triggers_initialized && store.back_triggers.is_empty() {
        store.back_triggers = default_back_triggers();
        store.back_triggers_initialized = true;
        needs_save = true;
    }
    validate_store(&mut store)?;
    if needs_save {
        let _ = save_store(data_dir, &store);
    }
    Ok(store)
}

pub fn parse_and_validate_store_json(raw: &str) -> Result<ProfilesStore, String> {
    if raw.len() as u64 > MAX_PROFILES_FILE_BYTES {
        return Err("导入文件体积超过 1MB 上限，已拒绝导入".to_string());
    }
    let mut store: ProfilesStore =
        serde_json::from_str(raw).map_err(|e| format!("导入文件 JSON 格式无效: {e}"))?;
    store.back_triggers_initialized = true;
    validate_store(&mut store)?;
    Ok(store)
}

pub fn save_store(data_dir: &Path, store: &ProfilesStore) -> Result<(), String> {
    let mut validated = store.clone();
    validate_store(&mut validated)?;

    fs::create_dir_all(data_dir).map_err(|e| format!("无法创建本地配置目录: {e}"))?;
    let payload =
        serde_json::to_string_pretty(&validated).map_err(|e| format!("序列化配置失败: {e}"))?;
    if payload.len() as u64 > MAX_PROFILES_FILE_BYTES {
        return Err("配置体积超过 1MB 限制，无法保存".to_string());
    }

    let target = data_dir.join(PROFILES_FILE_NAME);
    let tmp = data_dir.join(format!("{PROFILES_FILE_NAME}.tmp"));
    fs::write(&tmp, payload.as_bytes()).map_err(|e| format!("写入临时配置文件失败: {e}"))?;
    fs::rename(&tmp, &target).map_err(|e| format!("替换配置文件失败: {e}"))?;
    Ok(())
}
