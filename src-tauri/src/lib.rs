mod core;
mod models;
mod platform;

use crate::core::audit::AuditLog;
use crate::core::mapper::{spawn_macro_sequence, MappingEngine};
use crate::core::storage::{
    build_default_profile, load_or_init_store, now_unix_secs, parse_and_validate_store_json,
    resolve_data_dir, save_store,
};
use crate::models::{
    AuditEntry, BootstrapPayload, ControlId, KeyBinding, LiveControllerState, MappingProfile,
    PermissionStatus, ProfilesStore, UpdateCheckResult,
};
use crate::platform::{
    check_permissions, create_key_output_backend, open_permission_settings, start_gamepad_listener,
    GamepadControllerControl, KeyOutputBackend,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State};

struct AppRuntime {
    data_dir: PathBuf,
    store: Mutex<ProfilesStore>,
    engine: Mutex<MappingEngine>,
    output: Arc<Mutex<Box<dyn KeyOutputBackend>>>,
    macro_gen: Arc<AtomicU64>,
    hid_control: Mutex<Option<Box<dyn GamepadControllerControl>>>,
    audit: AuditLog,
    last_emit: Mutex<(Instant, Vec<ControlId>, [f32; 2], [f32; 2], f32, f32, bool)>,
}

impl AppRuntime {
    fn active_profile_from(store: &ProfilesStore) -> MappingProfile {
        store
            .profiles
            .iter()
            .find(|p| p.id == store.active_profile_id)
            .cloned()
            .unwrap_or_else(build_default_profile)
    }

    fn emit_live_state(&self, app: &AppHandle, state: &LiveControllerState, force: bool) {
        let should_emit = if force || state.last_triggered.is_some() || !state.newly_pressed.is_empty() {
            true
        } else if let Ok(mut guard) = self.last_emit.lock() {
            let (last_t, ref last_pressed, last_ls, last_rs, last_lt, last_rt, last_conn) = *guard;
            let buttons_changed = *last_pressed != state.pressed;
            let conn_changed = last_conn != state.controller.connected;
            let analog_moved = (last_ls[0] - state.left_stick[0]).abs() > 0.02
                || (last_ls[1] - state.left_stick[1]).abs() > 0.02
                || (last_rs[0] - state.right_stick[0]).abs() > 0.02
                || (last_rs[1] - state.right_stick[1]).abs() > 0.02
                || (last_lt - state.left_trigger).abs() > 0.02
                || (last_rt - state.right_trigger).abs() > 0.02;
            let interval_ok = last_t.elapsed() >= Duration::from_millis(16);

            if buttons_changed || conn_changed || (analog_moved && interval_ok) {
                *guard = (
                    Instant::now(),
                    state.pressed.clone(),
                    state.left_stick,
                    state.right_stick,
                    state.left_trigger,
                    state.right_trigger,
                    state.controller.connected,
                );
                true
            } else {
                false
            }
        } else {
            true
        };

        if should_emit {
            let _ = app.emit("controller-state", state);
        }
    }

    fn sync_engine_with_active(&self) -> Option<String> {
        self.macro_gen.fetch_add(1, Ordering::SeqCst);
        let (profile, mapping_active) = {
            let Ok(store) = self.store.lock() else {
                return None;
            };
            let profile = Self::active_profile_from(&store);
            let active = if let (Ok(mut engine), Ok(mut output)) =
                (self.engine.lock(), self.output.lock())
            {
                engine.apply_profile(&profile, output.as_mut());
                engine.set_back_triggers(&store.back_triggers, output.as_mut());
                engine.is_active()
            } else {
                false
            };
            (profile, active)
        };
        self.apply_exclusive_mode(mapping_active && profile.block_native_input)
    }

    fn apply_exclusive_mode(&self, want_exclusive: bool) -> Option<String> {
        if let Ok(guard) = self.hid_control.lock() {
            if let Some(ctrl) = guard.as_ref() {
                if let Err(warn_msg) = ctrl.set_exclusive(want_exclusive) {
                    self.audit.record("hid", "warn", warn_msg.clone());
                    return Some(warn_msg);
                }
            }
        }
        None
    }
}

#[tauri::command]
fn get_bootstrap(state: State<'_, Arc<AppRuntime>>) -> Result<BootstrapPayload, String> {
    let store = state
        .store
        .lock()
        .map_err(|_| "配置状态锁异常".to_string())?
        .clone();
    let (mapping_active, live_state) = {
        let engine = state
            .engine
            .lock()
            .map_err(|_| "映射引擎锁异常".to_string())?;
        (engine.is_active(), engine.current_live_state())
    };
    Ok(BootstrapPayload {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        store,
        mapping_active,
        permission: check_permissions(),
        live_state,
        data_dir: state.data_dir.to_string_lossy().into_owned(),
    })
}

#[tauri::command]
fn get_permission_status() -> PermissionStatus {
    check_permissions()
}

#[tauri::command]
fn open_accessibility_settings(state: State<'_, Arc<AppRuntime>>) -> Result<(), String> {
    state
        .audit
        .record("permission", "info", "用户打开系统辅助功能权限设置");
    open_permission_settings()
}

#[tauri::command]
fn set_mapping_active(
    active: bool,
    app: AppHandle,
    state: State<'_, Arc<AppRuntime>>,
) -> Result<bool, String> {
    if active {
        let perm = check_permissions();
        if !perm.accessibility_granted {
            state
                .audit
                .record("mapper", "warn", "尝试启动映射失败：缺少系统辅助功能权限");
            return Err("尚未授予「辅助功能」权限，无法全局发送按键。请先点击“打开权限设置”授权后再启动映射。".to_string());
        }
    }

    if !active {
        state.macro_gen.fetch_add(1, Ordering::SeqCst);
    }

    let (live, want_exclusive) = {
        let store = state
            .store
            .lock()
            .map_err(|_| "配置状态锁异常".to_string())?;
        let active_profile = AppRuntime::active_profile_from(&store);
        let mut engine = state
            .engine
            .lock()
            .map_err(|_| "映射引擎锁异常".to_string())?;
        let mut output = state
            .output
            .lock()
            .map_err(|_| "输出后端锁异常".to_string())?;
        engine.set_active(active, output.as_mut());
        (
            engine.current_live_state(),
            active && active_profile.block_native_input,
        )
    };

    let _ = state.apply_exclusive_mode(want_exclusive);

    state.audit.record(
        "mapper",
        "info",
        if active {
            "全局映射已启动"
        } else {
            "全局映射已停止（已释放所有挂起按键）"
        },
    );
    state.emit_live_state(&app, &live, true);
    Ok(active)
}

#[tauri::command]
fn switch_profile(
    profile_id: String,
    state: State<'_, Arc<AppRuntime>>,
) -> Result<ProfilesStore, String> {
    let updated = {
        let mut store = state
            .store
            .lock()
            .map_err(|_| "配置状态锁异常".to_string())?;
        if !store.profiles.iter().any(|p| p.id == profile_id) {
            return Err("未找到目标配置文件".to_string());
        }
        store.active_profile_id = profile_id.clone();
        save_store(&state.data_dir, &store)?;
        store.clone()
    };
    state.sync_engine_with_active();
    state
        .audit
        .record("profile", "info", format!("已切换配置: {profile_id}"));
    Ok(updated)
}

#[tauri::command]
fn update_binding(
    control: ControlId,
    binding: Option<KeyBinding>,
    state: State<'_, Arc<AppRuntime>>,
) -> Result<ProfilesStore, String> {
    let updated = {
        let mut store = state
            .store
            .lock()
            .map_err(|_| "配置状态锁异常".to_string())?;
        let active_id = store.active_profile_id.clone();
        let profile = store
            .profiles
            .iter_mut()
            .find(|p| p.id == active_id)
            .ok_or_else(|| "当前激活配置不存在".to_string())?;

        match binding {
            Some(b) => {
                profile.bindings.insert(control, b);
            }
            None => {
                profile.bindings.remove(&control);
            }
        }
        profile.updated_at = now_unix_secs();
        save_store(&state.data_dir, &store)?;
        store.clone()
    };
    state.sync_engine_with_active();
    Ok(updated)
}

#[tauri::command]
fn update_profile_settings(
    deadzone: f32,
    trigger_threshold: f32,
    block_native_input: bool,
    state: State<'_, Arc<AppRuntime>>,
) -> Result<ProfilesStore, String> {
    let updated = {
        let mut store = state
            .store
            .lock()
            .map_err(|_| "配置状态锁异常".to_string())?;
        let active_id = store.active_profile_id.clone();
        let profile = store
            .profiles
            .iter_mut()
            .find(|p| p.id == active_id)
            .ok_or_else(|| "当前激活配置不存在".to_string())?;

        profile.deadzone = deadzone.clamp(0.10, 0.85);
        profile.trigger_threshold = trigger_threshold.clamp(0.05, 0.95);
        profile.block_native_input = block_native_input;
        profile.updated_at = now_unix_secs();
        save_store(&state.data_dir, &store)?;
        store.clone()
    };
    let _ = state.sync_engine_with_active();
    Ok(updated)
}

#[tauri::command]
fn create_profile(
    name: String,
    copy_from_active: bool,
    state: State<'_, Arc<AppRuntime>>,
) -> Result<ProfilesStore, String> {
    let clean_name = name.trim().to_string();
    if clean_name.is_empty() || clean_name.chars().count() > 40 {
        return Err("配置名称不能为空且不超过 40 字".to_string());
    }

    let updated = {
        let mut store = state
            .store
            .lock()
            .map_err(|_| "配置状态锁异常".to_string())?;
        let id = format!("profile-{}", now_unix_secs());
        let unique_id = if store.profiles.iter().any(|p| p.id == id) {
            format!("{id}-{}", store.profiles.len() + 1)
        } else {
            id
        };

        let base = if copy_from_active {
            AppRuntime::active_profile_from(&store)
        } else {
            MappingProfile {
                id: unique_id.clone(),
                name: clean_name.clone(),
                deadzone: 0.35,
                trigger_threshold: 0.25,
                block_native_input: false,
                bindings: HashMap::new(),
                updated_at: now_unix_secs(),
            }
        };

        let new_profile = MappingProfile {
            id: unique_id.clone(),
            name: clean_name.clone(),
            deadzone: base.deadzone,
            trigger_threshold: base.trigger_threshold,
            block_native_input: base.block_native_input,
            bindings: base.bindings,
            updated_at: now_unix_secs(),
        };

        store.profiles.push(new_profile);
        store.active_profile_id = unique_id;
        save_store(&state.data_dir, &store)?;
        store.clone()
    };

    state.sync_engine_with_active();
    state
        .audit
        .record("profile", "info", format!("已新建配置文件: {clean_name}"));
    Ok(updated)
}

#[tauri::command]
fn rename_profile(
    profile_id: String,
    new_name: String,
    state: State<'_, Arc<AppRuntime>>,
) -> Result<ProfilesStore, String> {
    let clean_name = new_name.trim().to_string();
    if clean_name.is_empty() || clean_name.chars().count() > 40 {
        return Err("配置名称不能为空且不超过 40 字".to_string());
    }

    let updated = {
        let mut store = state
            .store
            .lock()
            .map_err(|_| "配置状态锁异常".to_string())?;
        let profile = store
            .profiles
            .iter_mut()
            .find(|p| p.id == profile_id)
            .ok_or_else(|| "未找到目标配置文件".to_string())?;
        profile.name = clean_name.clone();
        profile.updated_at = now_unix_secs();
        save_store(&state.data_dir, &store)?;
        store.clone()
    };

    state
        .audit
        .record("profile", "info", format!("已重命名配置为: {clean_name}"));
    Ok(updated)
}

#[tauri::command]
fn delete_profile(
    profile_id: String,
    state: State<'_, Arc<AppRuntime>>,
) -> Result<ProfilesStore, String> {
    let updated = {
        let mut store = state
            .store
            .lock()
            .map_err(|_| "配置状态锁异常".to_string())?;
        if store.profiles.len() <= 1 {
            return Err("至少需要保留一个配置文件，无法删除最后一个".to_string());
        }
        let orig_len = store.profiles.len();
        store.profiles.retain(|p| p.id != profile_id);
        if store.profiles.len() == orig_len {
            return Err("未找到目标配置文件".to_string());
        }
        if store.active_profile_id == profile_id {
            store.active_profile_id = store.profiles[0].id.clone();
        }
        save_store(&state.data_dir, &store)?;
        store.clone()
    };

    state.sync_engine_with_active();
    state
        .audit
        .record("profile", "info", format!("已删除配置: {profile_id}"));
    Ok(updated)
}

#[tauri::command]
fn reset_active_profile_bindings(
    state: State<'_, Arc<AppRuntime>>,
) -> Result<ProfilesStore, String> {
    let updated = {
        let mut store = state
            .store
            .lock()
            .map_err(|_| "配置状态锁异常".to_string())?;
        let active_id = store.active_profile_id.clone();
        let profile = store
            .profiles
            .iter_mut()
            .find(|p| p.id == active_id)
            .ok_or_else(|| "当前激活配置不存在".to_string())?;
        profile.bindings.clear();
        profile.updated_at = now_unix_secs();
        save_store(&state.data_dir, &store)?;
        store.clone()
    };
    state.sync_engine_with_active();
    state
        .audit
        .record("profile", "info", "已清空当前配置的全部按键绑定");
    Ok(updated)
}

#[tauri::command]
fn set_back_trigger_learning(
    learning: bool,
    state: State<'_, Arc<AppRuntime>>,
) -> Result<(), String> {
    let mut engine = state
        .engine
        .lock()
        .map_err(|_| "映射引擎锁异常".to_string())?;
    engine.set_learning_trigger(learning);
    Ok(())
}

#[tauri::command]
fn update_back_trigger(
    back_control: ControlId,
    chord: Vec<ControlId>,
    state: State<'_, Arc<AppRuntime>>,
) -> Result<ProfilesStore, String> {
    if !matches!(back_control, ControlId::BackLeft | ControlId::BackRight) {
        return Err("仅支持为左背键 L4 或右背键 R4 设置触发暗号".to_string());
    }
    let mut clean: Vec<ControlId> = Vec::new();
    for c in chord {
        if !matches!(c, ControlId::BackLeft | ControlId::BackRight) && !clean.contains(&c) {
            clean.push(c);
        }
    }
    if clean.len() > 4 {
        clean.truncate(4);
    }

    let updated = {
        let mut store = state
            .store
            .lock()
            .map_err(|_| "配置状态锁异常".to_string())?;
        if clean.is_empty() {
            store.back_triggers.remove(&back_control);
        } else {
            store.back_triggers.insert(back_control, clean.clone());
        }
        store.back_triggers_initialized = true;
        save_store(&state.data_dir, &store)?;
        store.clone()
    };

    let _ = state.sync_engine_with_active();
    state.audit.record(
        "back_trigger",
        "info",
        format!("更新背键触发暗号: {:?} -> {:?}", back_control, clean),
    );
    Ok(updated)
}

#[tauri::command]
fn export_profiles_to_desktop(
    app: AppHandle,
    state: State<'_, Arc<AppRuntime>>,
) -> Result<String, String> {
    let store = state
        .store
        .lock()
        .map_err(|_| "配置状态锁异常".to_string())?
        .clone();
    let payload =
        serde_json::to_string_pretty(&store).map_err(|e| format!("序列化配置失败: {e}"))?;

    let target_dir = app
        .path()
        .desktop_dir()
        .unwrap_or_else(|_| state.data_dir.clone());
    std::fs::create_dir_all(&target_dir).map_err(|e| format!("无法访问导出目录: {e}"))?;

    let file_name = "大帅映射-配置备份.json";
    let dest = target_dir.join(file_name);
    let tmp = target_dir.join(".ds-keymap-export.tmp");
    std::fs::write(&tmp, payload.as_bytes()).map_err(|e| format!("写入导出文件失败: {e}"))?;
    std::fs::rename(&tmp, &dest).map_err(|e| format!("保存导出文件失败: {e}"))?;

    state
        .audit
        .record("profile", "info", "已一键导出配置备份到桌面");
    Ok(dest.to_string_lossy().into_owned())
}

#[tauri::command]
fn import_profiles_json(
    raw_json: String,
    state: State<'_, Arc<AppRuntime>>,
) -> Result<ProfilesStore, String> {
    let imported = parse_and_validate_store_json(&raw_json)?;
    let updated = {
        let mut store = state
            .store
            .lock()
            .map_err(|_| "配置状态锁异常".to_string())?;
        save_store(&state.data_dir, &imported)?;
        *store = imported;
        store.clone()
    };
    let _ = state.sync_engine_with_active();
    state.audit.record(
        "profile",
        "info",
        format!("已导入配置备份（共 {} 套配置）", updated.profiles.len()),
    );
    Ok(updated)
}

const GITHUB_RELEASES_API: &str =
    "https://api.github.com/repos/iveryao/ds-keymap/releases/latest";
const GITHUB_RELEASES_PAGE: &str = "https://github.com/iveryao/ds-keymap/releases";

fn parse_semver(v: &str) -> (u32, u32, u32) {
    let trimmed = v.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split('-').next().unwrap_or(trimmed);
    let mut parts = core.split('.').map(|s| s.parse::<u32>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

#[tauri::command]
fn check_for_updates(state: State<'_, Arc<AppRuntime>>) -> Result<UpdateCheckResult, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    state
        .audit
        .record("updater", "info", "用户手动发起 GitHub 版本检查");

    let curl_bin = if cfg!(target_os = "windows") {
        "curl.exe"
    } else {
        "/usr/bin/curl"
    };

    let mut cmd = std::process::Command::new(curl_bin);
    cmd.args([
        "-sS",
        "-L",
        "--max-time",
        "8",
        "-H",
        "Accept: application/vnd.github+json",
        "-H",
        &format!("User-Agent: ds-keymap/{current}"),
        "-w",
        "\n%{http_code}",
        GITHUB_RELEASES_API,
    ]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }

    let output = cmd.output().map_err(|e| format!("无法发起更新检查：{e}"))?;

    if !output.status.success() {
        return Ok(UpdateCheckResult {
            current_version: current,
            latest_version: None,
            has_update: false,
            release_url: GITHUB_RELEASES_PAGE.to_string(),
            release_notes: String::new(),
            message: "暂时无法连接 GitHub（请检查网络或代理后重试）。".to_string(),
        });
    }

    let full = String::from_utf8_lossy(&output.stdout);
    let (body, status_str) = full.rsplit_once('\n').unwrap_or((full.as_ref(), "0"));
    let status: u16 = status_str.trim().parse().unwrap_or(0);

    if status == 404 {
        return Ok(UpdateCheckResult {
            current_version: current,
            latest_version: None,
            has_update: false,
            release_url: GITHUB_RELEASES_PAGE.to_string(),
            release_notes: String::new(),
            message: "暂未在 GitHub Releases 检测到公开版本（若仓库当前为私有或尚未发布首个 Release，公开并发布后即可自动检测）。".to_string(),
        });
    }

    if status != 200 {
        return Ok(UpdateCheckResult {
            current_version: current,
            latest_version: None,
            has_update: false,
            release_url: GITHUB_RELEASES_PAGE.to_string(),
            release_notes: String::new(),
            message: format!("GitHub 接口返回状态 {status}，请稍后再试。"),
        });
    }

    let json: serde_json::Value = serde_json::from_str(body)
        .map_err(|e| format!("解析 GitHub 发布信息失败：{e}"))?;
    let tag = json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let html_url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .filter(|u| u.starts_with("https://github.com/iveryao/ds-keymap"))
        .unwrap_or(GITHUB_RELEASES_PAGE)
        .to_string();
    let notes = json
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .chars()
        .take(1500)
        .collect::<String>();

    let has_update = !tag.is_empty() && parse_semver(&tag) > parse_semver(&current);
    let message = if has_update {
        format!("发现新版本 {tag}（当前版本 v{current}）！")
    } else if tag.is_empty() {
        "未读取到远端版本号，可前往 GitHub Releases 页面查看。".to_string()
    } else {
        format!("当前已是最新版本（v{current}）。")
    };

    Ok(UpdateCheckResult {
        current_version: current,
        latest_version: if tag.is_empty() { None } else { Some(tag) },
        has_update,
        release_url: html_url,
        release_notes: notes,
        message,
    })
}

#[tauri::command]
fn open_release_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://github.com/iveryao/ds-keymap") {
        return Err("仅允许打开大帅映射官方 GitHub 仓库页面".to_string());
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("打开浏览器失败：{e}"))?;
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .creation_flags(0x0800_0000)
            .spawn()
            .map_err(|e| format!("打开浏览器失败：{e}"))?;
    }
    Ok(())
}

#[tauri::command]
fn get_audit_logs(state: State<'_, Arc<AppRuntime>>) -> Vec<AuditEntry> {
    state.audit.snapshot()
}

pub fn run() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let default_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| PathBuf::from("./data"));
            let data_dir = resolve_data_dir(default_dir);

            let store = load_or_init_store(&data_dir).unwrap_or_else(|err| {
                eprintln!("加载本地配置失败，已回退默认配置: {err}");
                crate::core::storage::build_default_store()
            });

            let active_profile = AppRuntime::active_profile_from(&store);
            let engine = MappingEngine::new(&active_profile, &store.back_triggers);
            let runtime = Arc::new(AppRuntime {
                data_dir,
                store: Mutex::new(store),
                engine: Mutex::new(engine),
                output: Arc::new(Mutex::new(create_key_output_backend())),
                macro_gen: Arc::new(AtomicU64::new(1)),
                hid_control: Mutex::new(None),
                audit: AuditLog::new(),
                last_emit: Mutex::new((
                    Instant::now(),
                    Vec::new(),
                    [0.0, 0.0],
                    [0.0, 0.0],
                    0.0,
                    0.0,
                    false,
                )),
            });

            runtime.audit.record("app", "info", "ds-keymap 启动完成");

            let listener_runtime = Arc::clone(&runtime);
            let app_handle = app.handle().clone();
            let hid_ctrl = start_gamepad_listener(move |snapshot| {
                let (live_state, macros_to_run, current_gen) = {
                    let Ok(mut engine) = listener_runtime.engine.lock() else {
                        return;
                    };
                    let Ok(mut output) = listener_runtime.output.lock() else {
                        return;
                    };
                    let gen = listener_runtime.macro_gen.load(Ordering::SeqCst);
                    let (live, macros) =
                        engine.handle_snapshot(snapshot, output.as_mut(), &listener_runtime.macro_gen);
                    (live, macros, gen)
                };
                for seq in macros_to_run {
                    spawn_macro_sequence(
                        seq,
                        Arc::clone(&listener_runtime.output),
                        Arc::clone(&listener_runtime.macro_gen),
                        current_gen,
                    );
                }
                listener_runtime.emit_live_state(&app_handle, &live_state, false);
            });
            if let Ok(mut guard) = runtime.hid_control.lock() {
                *guard = Some(hid_ctrl);
            }

            app.manage(runtime);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_bootstrap,
            get_permission_status,
            open_accessibility_settings,
            set_mapping_active,
            switch_profile,
            update_binding,
            update_profile_settings,
            create_profile,
            rename_profile,
            delete_profile,
            reset_active_profile_bindings,
            set_back_trigger_learning,
            update_back_trigger,
            export_profiles_to_desktop,
            import_profiles_json,
            check_for_updates,
            open_release_url,
            get_audit_logs
        ])
        .build(tauri::generate_context!())
        .expect("构建 ds-keymap 应用失败");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            if let Some(runtime) = app_handle.try_state::<Arc<AppRuntime>>() {
                runtime.macro_gen.fetch_add(1, Ordering::SeqCst);
                let _ = runtime.apply_exclusive_mode(false);
                if let (Ok(mut engine), Ok(mut output)) =
                    (runtime.engine.lock(), runtime.output.lock())
                {
                    engine.release_all(output.as_mut());
                }
            }
        }
    });
}
