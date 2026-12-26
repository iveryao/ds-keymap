import React, { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ProfileBar } from "./components/ProfileBar";
import { SequenceEditorModal } from "./components/SequenceEditorModal";
import { XboxControllerSvg, type ActionFeedItem } from "./components/XboxControllerSvg";
import { isModifierCode, keyboardEventToBinding } from "./keycodes";
import {
  CONTROL_META,
  DISABLED_KEY_CODE,
  MACRO_KEY_CODE,
  type BootstrapPayload,
  type ControlId,
  type KeyBinding,
  type LiveControllerState,
  type PermissionStatus,
  type ProfilesStore,
  type UpdateCheckResult,
} from "./types";

const EMPTY_LIVE_STATE: LiveControllerState = {
  controller: {
    connected: false,
    name: "",
    vendorId: 0,
    productId: 0,
    transport: "",
  },
  pressed: [],
  leftStick: [0, 0],
  rightStick: [0, 0],
  leftTrigger: 0,
  rightTrigger: 0,
  mappingActive: false,
  lastTriggered: null,
};

export const App: React.FC = () => {
  const [store, setStore] = useState<ProfilesStore | null>(null);
  const [appVersion, setAppVersion] = useState("1.0.1");
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [updateResult, setUpdateResult] = useState<UpdateCheckResult | null>(null);
  const [live, setLive] = useState<LiveControllerState>(EMPTY_LIVE_STATE);
  const [mappingActive, setMappingActive] = useState(false);
  const [permission, setPermission] = useState<PermissionStatus | null>(null);
  const [dataDir, setDataDir] = useState("");
  const [selectedControl, setSelectedControl] = useState<ControlId | null>("a");
  const [capturingKey, setCapturingKey] = useState(false);
  const [sequenceModalOpen, setSequenceModalOpen] = useState(false);
  const [confirmClearAllOpen, setConfirmClearAllOpen] = useState(false);
  const [learningBackTrigger, setLearningBackTrigger] = useState<
    "back_left" | "back_right" | null
  >(null);
  const [capturedChordPreview, setCapturedChordPreview] = useState<ControlId[]>([]);
  const [actionFeed, setActionFeed] = useState<ActionFeedItem[]>([]);
  const [autoFollowPad, setAutoFollowPad] = useState(true);
  const [toast, setToast] = useState<{ type: "ok" | "error"; text: string } | null>(null);

  const autoFollowRef = useRef(autoFollowPad);
  const mappingActiveRef = useRef(mappingActive);
  const learningBackRef = useRef<"back_left" | "back_right" | null>(null);
  const chordBufferRef = useRef<ControlId[]>([]);
  const feedIdRef = useRef(1);
  autoFollowRef.current = autoFollowPad;
  mappingActiveRef.current = mappingActive;
  learningBackRef.current = learningBackTrigger;

  const showToast = (type: "ok" | "error", text: string) => {
    setToast({ type, text });
    window.setTimeout(() => {
      setToast((curr) => (curr?.text === text ? null : curr));
    }, 3200);
  };

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let mounted = true;

    const init = async () => {
      try {
        const data = await invoke<BootstrapPayload>("get_bootstrap");
        if (!mounted) return;
        setAppVersion(data.appVersion || "1.0.1");
        setStore(data.store);
        setMappingActive(data.mappingActive);
        setPermission(data.permission);
        setLive(data.liveState);
        setDataDir(data.dataDir);
      } catch (err) {
        showToast("error", `初始化失败：${String(err)}`);
      }

      unlisten = await listen<LiveControllerState>("controller-state", (event) => {
        if (!mounted) return;
        const payload = event.payload;
        setLive(payload);
        setMappingActive(payload.mappingActive);

        // Append newly triggered controls to the live action sequence monitor
        const newly = payload.newlyPressed ?? (payload.lastTriggered ? [payload.lastTriggered] : []);
        if (newly.length > 0) {
          const text = newly.map((c) => CONTROL_META[c].short).join("+");
          const itemId = feedIdRef.current++;
          setActionFeed((prev) => [...prev.slice(-13), { id: itemId, text }]);
        }

        // Handle back-button chord learning mode
        const learningTarget = learningBackRef.current;
        if (learningTarget) {
          const rawPressed = payload.pressed.filter(
            (c) => c !== "back_left" && c !== "back_right"
          );
          if (rawPressed.length > 0) {
            const nextBuf = [...chordBufferRef.current];
            for (const c of rawPressed) {
              if (!nextBuf.includes(c) && nextBuf.length < 4) {
                nextBuf.push(c);
              }
            }
            chordBufferRef.current = nextBuf;
            setCapturedChordPreview(nextBuf);
          } else if (chordBufferRef.current.length > 0) {
            // Released all buttons -> finish and save chord automatically!
            const finalChord = [...chordBufferRef.current];
            chordBufferRef.current = [];
            learningBackRef.current = null;
            setLearningBackTrigger(null);
            setCapturedChordPreview([]);
            void finishLearningBackTrigger(learningTarget, finalChord);
          }
          return;
        }

        // When mapping is paused and auto-follow is enabled, pressing any controller key selects it immediately
        if (
          payload.lastTriggered &&
          autoFollowRef.current &&
          !mappingActiveRef.current
        ) {
          setSelectedControl(payload.lastTriggered);
        }
      });
    };

    void init();
    return () => {
      mounted = false;
      if (unlisten) unlisten();
    };
  }, []);

  const activeProfile = useMemo(() => {
    if (!store) return null;
    return (
      store.profiles.find((p) => p.id === store.activeProfileId) ??
      store.profiles[0] ??
      null
    );
  }, [store]);

  const pressedSet = useMemo(() => new Set<ControlId>(live.pressed), [live.pressed]);

  // Capture keyboard shortcut when user is binding a control
  useEffect(() => {
    if (!capturingKey || !selectedControl) return;

    let pendingStandaloneMod: KeyBinding | null = null;

    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();

      if (e.code === "Escape" && !e.metaKey && !e.ctrlKey && !e.altKey && !e.shiftKey) {
        // Allow binding Esc? Wait: double-check UX — users may want to bind Escape!
        // So we bind Escape directly as a normal key, and provide a Cancel button to abort capture.
      }

      const binding = keyboardEventToBinding(e);
      if (!binding) {
        showToast("error", `暂不支持按键：${e.code}`);
        return;
      }

      if (isModifierCode(e.code)) {
        pendingStandaloneMod = binding;
        return;
      }

      pendingStandaloneMod = null;
      void saveBinding(selectedControl, binding);
      setCapturingKey(false);
    };

    const onKeyUp = (e: KeyboardEvent) => {
      if (pendingStandaloneMod && isModifierCode(e.code)) {
        e.preventDefault();
        e.stopPropagation();
        const modBinding = pendingStandaloneMod;
        pendingStandaloneMod = null;
        void saveBinding(selectedControl, modBinding);
        setCapturingKey(false);
      }
    };

    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("keyup", onKeyUp, true);
    return () => {
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("keyup", onKeyUp, true);
    };
  }, [capturingKey, selectedControl]);

  const saveBinding = async (control: ControlId, binding: KeyBinding | null) => {
    try {
      const next = await invoke<ProfilesStore>("update_binding", { control, binding });
      setStore(next);
      const ctrlName = CONTROL_META[control].name;
      showToast(
        "ok",
        binding
          ? binding.key === DISABLED_KEY_CODE
            ? `已将 ${ctrlName} 设为空（禁用）`
            : binding.key === MACRO_KEY_CODE
              ? `已保存 ${ctrlName} 动作序列（${binding.sequence?.length ?? 0} 步）`
              : `已保存：${ctrlName} → ${binding.label}`
          : `已清除 ${ctrlName} 的映射`
      );
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleSetDisabledBinding = async (control: ControlId) => {
    await saveBinding(control, {
      key: DISABLED_KEY_CODE,
      modifiers: [],
      label: "空（禁用）",
    });
    setCapturingKey(false);
  };

  const startLearningBackTrigger = async (target: "back_left" | "back_right") => {
    try {
      setCapturingKey(false);
      chordBufferRef.current = [];
      setCapturedChordPreview([]);
      await invoke("set_back_trigger_learning", { learning: true });
      learningBackRef.current = target;
      setLearningBackTrigger(target);
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const cancelLearningBackTrigger = async () => {
    chordBufferRef.current = [];
    learningBackRef.current = null;
    setLearningBackTrigger(null);
    setCapturedChordPreview([]);
    try {
      await invoke("set_back_trigger_learning", { learning: false });
    } catch {
      // ignore
    }
  };

  const finishLearningBackTrigger = async (
    target: "back_left" | "back_right",
    chord: ControlId[]
  ) => {
    try {
      await invoke("set_back_trigger_learning", { learning: false });
      const next = await invoke<ProfilesStore>("update_back_trigger", {
        backControl: target,
        chord,
      });
      setStore(next);
      const chordText = chord.map((c) => CONTROL_META[c].short).join(" + ");
      showToast(
        "ok",
        `已绑定 ${CONTROL_META[target].name} 暗号：${chordText}（按背键即可独立触发）`
      );
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const resetDefaultBackTrigger = async (target: "back_left" | "back_right") => {
    const preset: ControlId[] =
      target === "back_left" ? ["view", "l3"] : ["menu", "r3"];
    await finishLearningBackTrigger(target, preset);
  };

  const clearBackTrigger = async (target: "back_left" | "back_right") => {
    try {
      const next = await invoke<ProfilesStore>("update_back_trigger", {
        backControl: target,
        chord: [],
      });
      setStore(next);
      showToast("ok", `已清除 ${CONTROL_META[target].name} 的触发暗号`);
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleToggleMapping = async () => {
    const target = !mappingActive;
    try {
      const result = await invoke<boolean>("set_mapping_active", { active: target });
      setMappingActive(result);
      if (result) {
        setCapturingKey(false);
      }
      showToast("ok", result ? "全局映射已启动，切到任意软件即可使用" : "已停止全局映射");
    } catch (err) {
      showToast("error", String(err));
      const perm = await invoke<PermissionStatus>("get_permission_status");
      setPermission(perm);
    }
  };

  const handleRefreshPermission = async () => {
    try {
      const perm = await invoke<PermissionStatus>("get_permission_status");
      setPermission(perm);
      showToast(
        perm.accessibilityGranted ? "ok" : "error",
        perm.accessibilityGranted
          ? "辅助功能权限已生效，现在可以启动全局映射了"
          : "系统暂未检测到权限生效（授权后如仍未生效，重启软件即可）"
      );
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleOpenSettings = async () => {
    try {
      await invoke("open_accessibility_settings");
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleSwitchProfile = async (profileId: string) => {
    try {
      const next = await invoke<ProfilesStore>("switch_profile", { profileId });
      setStore(next);
      const name = next.profiles.find((p) => p.id === profileId)?.name ?? "";
      showToast("ok", `已切换到配置文件「${name}」`);
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleCreateProfile = async (name: string, copyFromActive: boolean) => {
    try {
      const next = await invoke<ProfilesStore>("create_profile", {
        name,
        copyFromActive,
      });
      setStore(next);
      showToast("ok", `已保存并切换到「${name}」`);
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleRenameProfile = async (profileId: string, newName: string) => {
    try {
      const next = await invoke<ProfilesStore>("rename_profile", {
        profileId,
        newName,
      });
      setStore(next);
      showToast("ok", `已重命名为「${newName}」`);
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleDeleteProfile = async (profileId: string) => {
    try {
      const next = await invoke<ProfilesStore>("delete_profile", { profileId });
      setStore(next);
      showToast("ok", "已删除配置文件");
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleUpdateTuning = async (
    deadzone: number,
    triggerThreshold: number,
    blockNativeInput: boolean
  ) => {
    try {
      const next = await invoke<ProfilesStore>("update_profile_settings", {
        deadzone,
        triggerThreshold,
        blockNativeInput,
      });
      setStore(next);
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleClearAllBindings = async () => {
    if (!activeProfile) return;
    setConfirmClearAllOpen(false);
    try {
      const next = await invoke<ProfilesStore>("reset_active_profile_bindings");
      setStore(next);
      showToast("ok", "已清空当前配置的全部映射");
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const handleExportProfiles = async () => {
    try {
      const savedPath = await invoke<string>("export_profiles_to_desktop");
      const fileName = savedPath.split(/[\\/]/).pop() ?? savedPath;
      showToast("ok", `已导出到桌面：${fileName}`);
    } catch (err) {
      showToast("error", `导出失败：${String(err)}`);
    }
  };

  const handleImportProfiles = async (rawJson: string) => {
    try {
      const next = await invoke<ProfilesStore>("import_profiles_json", { rawJson });
      setStore(next);
      showToast("ok", `已成功导入 ${next.profiles.length} 套配置与背键暗号`);
    } catch (err) {
      showToast("error", `导入失败：${String(err)}`);
    }
  };

  const handleCheckUpdate = async () => {
    if (checkingUpdate) return;
    setCheckingUpdate(true);
    try {
      const res = await invoke<UpdateCheckResult>("check_for_updates");
      setUpdateResult(res);
    } catch (err) {
      showToast("error", String(err));
    } finally {
      setCheckingUpdate(false);
    }
  };

  const handleOpenReleaseUrl = async (url: string) => {
    try {
      await invoke("open_release_url", { url });
    } catch (err) {
      showToast("error", String(err));
    }
  };

  const selectedMeta = selectedControl ? CONTROL_META[selectedControl] : null;
  const selectedBinding =
    selectedControl && activeProfile ? activeProfile.bindings[selectedControl] ?? null : null;
  const isSelectedBackPaddle =
    selectedControl === "back_left" || selectedControl === "back_right";
  const selectedBackChord =
    isSelectedBackPaddle && store?.backTriggers
      ? store.backTriggers[selectedControl] ?? []
      : [];

  const boundEntries = useMemo(() => {
    if (!activeProfile) return [];
    return (Object.entries(activeProfile.bindings) as [ControlId, KeyBinding | undefined][])
      .filter((entry): entry is [ControlId, KeyBinding] => Boolean(entry[1]));
  }, [activeProfile]);

  return (
    <div className="app-shell">
      <header className="top-bar">
        <div className="brand-block">
          <div className="brand-title">
            大帅映射 <span className="version-badge">v{appVersion}</span>
            <button
              type="button"
              className="btn-update-mini"
              disabled={checkingUpdate}
              title="手动向 GitHub Releases 检查是否有新版本（平时不联网）"
              onClick={() => void handleCheckUpdate()}
            >
              {checkingUpdate ? "检查中…" : "检查更新"}
            </button>
          </div>
          <div
            className={`conn-pill ${live.controller.connected ? "is-online" : "is-offline"}`}
          >
            <span className="status-dot" />
            {live.controller.connected
              ? `${live.controller.name} (${live.controller.transport})`
              : "未检测到手柄 · 请开启蓝牙连接"}
          </div>
        </div>

        {store && (
          <ProfileBar
            profiles={store.profiles}
            activeProfileId={store.activeProfileId}
            onSwitch={(id) => void handleSwitchProfile(id)}
            onCreate={handleCreateProfile}
            onRename={handleRenameProfile}
            onDelete={handleDeleteProfile}
            onExport={handleExportProfiles}
            onImport={handleImportProfiles}
          />
        )}

        <div className="power-block">
          <button
            type="button"
            className={`btn btn-power ${mappingActive ? "is-running" : "is-stopped"}`}
            onClick={() => void handleToggleMapping()}
          >
            {mappingActive ? "⏹ 停止映射" : "▶ 启动映射"}
          </button>
        </div>
      </header>

      {permission && !permission.accessibilityGranted && (
        <div className="permission-banner">
          <div className="permission-text">
            <strong>需要系统辅助功能权限：</strong>
            {permission.hint}
          </div>
          <div className="permission-actions">
            <button type="button" className="btn btn-warn" onClick={() => void handleOpenSettings()}>
              打开系统设置
            </button>
            <button
              type="button"
              className="btn btn-subtle"
              onClick={() => void handleRefreshPermission()}
            >
              我已授权，重新检测
            </button>
          </div>
        </div>
      )}

      <main className="workspace">
        <section className="stage-card">
          <div className="stage-header">
            <div>
              <h2>扁平手柄实时映射视图</h2>
              <p className="muted">
                {mappingActive
                  ? "全局映射运行中：现在切到任何软件，手柄都会按右侧配置当键盘用。"
                  : "映射已停止：按手柄任意键可实时亮起并自动选中，方便快速改键。"}
              </p>
            </div>
            <label className="toggle-pill">
              <input
                type="checkbox"
                checked={autoFollowPad}
                onChange={(e) => setAutoFollowPad(e.target.checked)}
              />
              <span>按手柄键自动选中</span>
            </label>
          </div>

          <XboxControllerSvg
            pressed={pressedSet}
            selected={selectedControl}
            bindings={activeProfile?.bindings ?? {}}
            backTriggers={store?.backTriggers ?? {}}
            actionFeed={actionFeed}
            onClearFeed={() => setActionFeed([])}
            leftStick={live.leftStick}
            rightStick={live.rightStick}
            leftTrigger={live.leftTrigger}
            rightTrigger={live.rightTrigger}
            onSelect={(id) => {
              if (learningBackTrigger) {
                void cancelLearningBackTrigger();
              }
              setSelectedControl(id);
              setCapturingKey(false);
            }}
          />
        </section>

        <aside className="inspector-card">
          <div className="inspector-section">
            <div className="section-title-row">
              <h3>按键映射设置</h3>
              <span className="saved-hint">更改自动保存</span>
            </div>

            {selectedControl && selectedMeta ? (
              <div className="binding-box">
                <div className="selected-header">
                  <span className="selected-group">{selectedMeta.group}</span>
                  <strong className="selected-name">{selectedMeta.name}</strong>
                  {isSelectedBackPaddle && (
                    <span
                      className={`ready-pill ${
                        selectedBackChord.length > 0 ? "is-ready" : ""
                      }`}
                    >
                      {selectedBackChord.length > 0 ? "已就绪" : "待设暗号"}
                    </span>
                  )}
                </div>

                {isSelectedBackPaddle && (
                  <div className="back-chord-box">
                    <div className="step-badge-row">
                      <span className="step-num">第 1 步</span>
                      <span className="step-title">识别背键暗号</span>
                      <span
                        className={`keycap keycap-sm ${
                          selectedBackChord.length === 0 ? "is-empty" : ""
                        }`}
                      >
                        {selectedBackChord.length > 0
                          ? selectedBackChord.map((c) => CONTROL_META[c].short).join(" + ")
                          : "未设置"}
                      </span>
                    </div>

                    {learningBackTrigger === selectedControl ? (
                      <div className="capture-active">
                        <div className="capture-pulse">
                          请按一下手柄{selectedControl === "back_left" ? "左背键" : "右背键"}并松开（自动保存）…
                          {capturedChordPreview.length > 0 && (
                            <div style={{ marginTop: 4, fontWeight: 700 }}>
                              已检测到：
                              {capturedChordPreview
                                .map((c) => CONTROL_META[c].short)
                                .join(" + ")}
                            </div>
                          )}
                        </div>
                        <button
                          type="button"
                          className="btn btn-subtle"
                          onClick={() => void cancelLearningBackTrigger()}
                        >
                          取消录制
                        </button>
                      </div>
                    ) : (
                      <>
                        <p className="step-guide-text">
                          {selectedBackChord.length > 0
                            ? `已默认配好 ${selectedBackChord
                                .map((c) => CONTROL_META[c].short)
                                .join(" + ")}：现在直接按一下手柄${
                                selectedControl === "back_left" ? "左背键" : "右背键"
                              }，看到下方亮绿灯即可直接去第 2 步设键盘键！`
                            : "点下方按钮并按一下手柄背键，软件就会自动记住它的暗号。"}
                        </p>
                        <div className="binding-actions">
                          <button
                            type="button"
                            className="btn btn-subtle"
                            disabled={mappingActive}
                            onClick={() => void startLearningBackTrigger(selectedControl)}
                          >
                            重新按背键录制
                          </button>
                          <button
                            type="button"
                            className="btn btn-subtle"
                            disabled={mappingActive}
                            onClick={() => void resetDefaultBackTrigger(selectedControl)}
                          >
                            设为 {selectedControl === "back_left" ? "View+L3" : "Menu+R3"}
                          </button>
                          {selectedBackChord.length > 0 && (
                            <button
                              type="button"
                              className="btn btn-subtle btn-danger-text"
                              disabled={mappingActive}
                              onClick={() => void clearBackTrigger(selectedControl)}
                            >
                              清除
                            </button>
                          )}
                        </div>
                      </>
                    )}
                  </div>
                )}

                <div className={isSelectedBackPaddle ? "step2-box" : ""}>
                  {isSelectedBackPaddle && (
                    <div className="step-badge-row" style={{ marginBottom: 8 }}>
                      <span className="step-num">第 2 步</span>
                      <span className="step-title">设置成什么键盘键</span>
                    </div>
                  )}

                  <div className="current-mapping-row">
                    <span className="muted">当前映射为：</span>
                    <span
                      className={`keycap ${
                        !selectedBinding
                          ? "is-empty"
                          : selectedBinding.key === DISABLED_KEY_CODE
                            ? "is-disabled-cap"
                            : selectedBinding.key === MACRO_KEY_CODE
                              ? "is-macro-cap"
                              : ""
                      }`}
                    >
                      {selectedBinding
                        ? selectedBinding.key === DISABLED_KEY_CODE
                          ? "⊘ 空（禁用）"
                          : selectedBinding.key === MACRO_KEY_CODE
                            ? `⚡ ${selectedBinding.label}`
                            : selectedBinding.label
                        : "未绑定"}
                    </span>
                  </div>

                  {selectedBinding?.key === MACRO_KEY_CODE &&
                    selectedBinding.sequence &&
                    selectedBinding.sequence.length > 0 && (
                      <div className="macro-preview-chips">
                        {selectedBinding.sequence.slice(0, 6).map((step, i) => (
                          <React.Fragment key={i}>
                            {i > 0 && <span className="macro-sep">›</span>}
                            <span
                              className={`macro-chip ${
                                step.kind === "delay" ? "is-delay" : ""
                              }`}
                            >
                              {step.kind === "delay"
                                ? `${step.ms}ms`
                                : `${step.label}${
                                    step.action === "down"
                                      ? "按"
                                      : step.action === "up"
                                        ? "抬"
                                        : ""
                                  }`}
                            </span>
                          </React.Fragment>
                        ))}
                        {selectedBinding.sequence.length > 6 && (
                          <span className="macro-sep">
                            …共{selectedBinding.sequence.length}步
                          </span>
                        )}
                      </div>
                    )}

                  {capturingKey ? (
                    <div className="capture-active" style={{ marginTop: 8 }}>
                      <div className="capture-pulse">
                        请直接按下键盘按键或组合键（如 Space、⌘C）…
                      </div>
                      <button
                        type="button"
                        className="btn btn-subtle"
                        onClick={() => setCapturingKey(false)}
                      >
                        取消录入
                      </button>
                    </div>
                  ) : (
                    <div className="binding-actions-stack" style={{ marginTop: 8 }}>
                      <button
                        type="button"
                        className="btn btn-primary"
                        disabled={mappingActive}
                        title={mappingActive ? "请先停止映射再录入新按键，避免冲突" : ""}
                        onClick={() => setCapturingKey(true)}
                      >
                        按下键盘设置单键
                      </button>

                      <div className="mouse-quick-row">
                        <button
                          type="button"
                          className="btn-chip"
                          disabled={mappingActive}
                          onClick={() =>
                            void saveBinding(selectedControl, {
                              key: "MouseLeft",
                              modifiers: [],
                              label: "鼠标左键",
                            })
                          }
                        >
                          鼠标左键
                        </button>
                        <button
                          type="button"
                          className="btn-chip"
                          disabled={mappingActive}
                          onClick={() =>
                            void saveBinding(selectedControl, {
                              key: "MouseRight",
                              modifiers: [],
                              label: "鼠标右键",
                            })
                          }
                        >
                          鼠标右键
                        </button>
                        <button
                          type="button"
                          className="btn-chip"
                          disabled={mappingActive}
                          onClick={() =>
                            void saveBinding(selectedControl, {
                              key: "MouseMiddle",
                              modifiers: [],
                              label: "鼠标中键",
                            })
                          }
                        >
                          鼠标中键
                        </button>
                      </div>

                      <button
                        type="button"
                        className="btn btn-macro"
                        disabled={mappingActive}
                        title="自定义多步按键/鼠标与毫秒延迟（例如：空格 → 延迟50ms → 鼠标左键）"
                        onClick={() => setSequenceModalOpen(true)}
                      >
                        ⚡ 编辑动作序列（自定义延迟 / 连招）
                      </button>

                      <div className="binding-actions">
                        <button
                          type="button"
                          className="btn btn-subtle"
                          disabled={mappingActive}
                          title="将该键明确映射为空（不触发任何键盘按键）"
                          onClick={() => void handleSetDisabledBinding(selectedControl)}
                        >
                          ⊘ 设为空（禁用）
                        </button>
                        {selectedBinding && (
                          <button
                            type="button"
                            className="btn btn-subtle btn-danger-text"
                            onClick={() => void saveBinding(selectedControl, null)}
                          >
                            清除
                          </button>
                        )}
                      </div>
                    </div>
                  )}
                </div>

                {mappingActive && (
                  <p className="mini-tip">提示：如需改键，请先点右上角「停止映射」。</p>
                )}
              </div>
            ) : (
              <p className="muted">点击左侧手柄任意按键，或直接按手柄上的键即可开始设置。</p>
            )}
          </div>

          {activeProfile && (
            <div className="inspector-section">
              <h3>摇杆与扳机灵敏度</h3>
              <div className="slider-row">
                <div className="slider-label">
                  <span>摇杆触发死区</span>
                  <strong>{Math.round(activeProfile.deadzone * 100)}%</strong>
                </div>
                <input
                  type="range"
                  min={0.15}
                  max={0.75}
                  step={0.05}
                  value={activeProfile.deadzone}
                  onChange={(e) =>
                    void handleUpdateTuning(
                      Number(e.target.value),
                      activeProfile.triggerThreshold,
                      activeProfile.blockNativeInput
                    )
                  }
                />
              </div>

              <div className="slider-row">
                <div className="slider-label">
                  <span>扳机触发阈值</span>
                  <strong>{Math.round(activeProfile.triggerThreshold * 100)}%</strong>
                </div>
                <input
                  type="range"
                  min={0.1}
                  max={0.85}
                  step={0.05}
                  value={activeProfile.triggerThreshold}
                  onChange={(e) =>
                    void handleUpdateTuning(
                      activeProfile.deadzone,
                      Number(e.target.value),
                      activeProfile.blockNativeInput
                    )
                  }
                />
              </div>

              <label className="native-block-row">
                <input
                  type="checkbox"
                  checked={activeProfile.blockNativeInput}
                  onChange={(e) =>
                    void handleUpdateTuning(
                      activeProfile.deadzone,
                      activeProfile.triggerThreshold,
                      e.target.checked
                    )
                  }
                />
                <span>
                  屏蔽手柄原生信号（让设为空的功能键彻底失效）
                </span>
              </label>
            </div>
          )}

          <div className="inspector-section inspector-list-section">
            <div className="section-title-row">
              <h3>已映射列表（{boundEntries.length}）</h3>
              {boundEntries.length > 0 && (
                <button
                  type="button"
                  className="btn-link danger"
                  onClick={() => setConfirmClearAllOpen(true)}
                >
                  全部清空
                </button>
              )}
            </div>

            {boundEntries.length === 0 ? (
              <p className="muted">当前配置暂无按键映射。</p>
            ) : (
              <ul className="binding-list">
                {boundEntries.map(([ctrlId, bind]) => (
                  <li
                    key={ctrlId}
                    className={`binding-item ${selectedControl === ctrlId ? "is-selected" : ""}`}
                    onClick={() => {
                      setSelectedControl(ctrlId);
                      setCapturingKey(false);
                    }}
                  >
                    <span>{CONTROL_META[ctrlId].name}</span>
                    <span
                      className={`keycap keycap-sm ${
                        bind.key === DISABLED_KEY_CODE
                          ? "is-disabled-cap"
                          : bind.key === MACRO_KEY_CODE
                            ? "is-macro-cap"
                            : ""
                      }`}
                    >
                      {bind.key === DISABLED_KEY_CODE
                        ? "⊘ 空"
                        : bind.key === MACRO_KEY_CODE
                          ? `⚡ ${bind.label}`
                          : bind.label}
                    </span>
                  </li>
                ))}
              </ul>
            )}

            {dataDir && (
              <div className="data-dir-foot" title={dataDir}>
                配置本地存储：{dataDir}
              </div>
            )}
          </div>
        </aside>
      </main>

      {sequenceModalOpen && selectedControl && selectedMeta && (
        <SequenceEditorModal
          controlName={selectedMeta.name}
          initialSteps={
            selectedBinding?.key === MACRO_KEY_CODE && selectedBinding.sequence
              ? selectedBinding.sequence
              : []
          }
          onClose={() => setSequenceModalOpen(false)}
          onSave={async (binding) => {
            await saveBinding(selectedControl, binding);
          }}
        />
      )}

      {confirmClearAllOpen && activeProfile && (
        <div className="modal-backdrop" onClick={() => setConfirmClearAllOpen(false)}>
          <div className="modal-card" onClick={(e) => e.stopPropagation()}>
            <h3>确认清空全部按键映射</h3>
            <p className="muted" style={{ fontSize: 13, lineHeight: 1.5 }}>
              确定清空配置文件「<strong>{activeProfile.name}</strong>」里的全部按键映射吗？
            </p>
            <div className="modal-actions">
              <button
                type="button"
                className="btn btn-subtle"
                onClick={() => setConfirmClearAllOpen(false)}
              >
                取消
              </button>
              <button
                type="button"
                className="btn btn-power is-running"
                style={{ minWidth: 80, padding: "7px 14px", fontSize: 13 }}
                onClick={() => void handleClearAllBindings()}
              >
                确认清空
              </button>
            </div>
          </div>
        </div>
      )}

      {updateResult && (
        <div className="modal-backdrop" onClick={() => setUpdateResult(null)}>
          <div className="modal-card update-modal" onClick={(e) => e.stopPropagation()}>
            <h3>{updateResult.hasUpdate ? "🎉 发现新版本" : "检查更新"}</h3>
            <p className="update-summary">{updateResult.message}</p>
            <div className="update-meta-row">
              <span>当前版本：v{updateResult.currentVersion}</span>
              {updateResult.latestVersion && (
                <span>最新版本：{updateResult.latestVersion}</span>
              )}
            </div>
            {updateResult.releaseNotes && (
              <div className="update-notes">{updateResult.releaseNotes}</div>
            )}
            <div className="modal-actions">
              <button
                type="button"
                className="btn btn-subtle"
                onClick={() => setUpdateResult(null)}
              >
                关闭
              </button>
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => {
                  const url = updateResult.releaseUrl;
                  setUpdateResult(null);
                  void handleOpenReleaseUrl(url);
                }}
              >
                {updateResult.hasUpdate ? "前往 GitHub 下载新版" : "打开 GitHub Releases"}
              </button>
            </div>
          </div>
        </div>
      )}

      {toast && <div className={`toast toast-${toast.type}`}>{toast.text}</div>}
    </div>
  );
};
