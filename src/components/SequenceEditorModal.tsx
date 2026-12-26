import React, { useEffect, useState } from "react";
import { isModifierCode, keyboardEventToBinding } from "../keycodes";
import type { KeyBinding, MacroStep, StepAction } from "../types";

interface SequenceEditorModalProps {
  controlName: string;
  initialSteps: MacroStep[];
  onClose: () => void;
  onSave: (binding: KeyBinding) => Promise<void>;
}

const MOUSE_PRESETS: Array<{ key: string; label: string }> = [
  { key: "MouseLeft", label: "鼠标左键" },
  { key: "MouseRight", label: "鼠标右键" },
  { key: "MouseMiddle", label: "鼠标中键" },
];

export const SequenceEditorModal: React.FC<SequenceEditorModalProps> = ({
  controlName,
  initialSteps,
  onClose,
  onSave,
}) => {
  const [steps, setSteps] = useState<MacroStep[]>(() =>
    initialSteps.length > 0 ? initialSteps.map((s) => ({ ...s })) : []
  );
  const [capturingKey, setCapturingKey] = useState(false);
  const [delayInput, setDelayInput] = useState(50);

  useEffect(() => {
    if (!capturingKey) return;
    let pendingMod: KeyBinding | null = null;

    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      const b = keyboardEventToBinding(e);
      if (!b) return;
      if (isModifierCode(e.code)) {
        pendingMod = b;
        return;
      }
      pendingMod = null;
      addKeyStep(b.key, b.modifiers, b.label);
      setCapturingKey(false);
    };

    const onKeyUp = (e: KeyboardEvent) => {
      if (pendingMod && isModifierCode(e.code)) {
        e.preventDefault();
        e.stopPropagation();
        const mod = pendingMod;
        pendingMod = null;
        addKeyStep(mod.key, mod.modifiers, mod.label);
        setCapturingKey(false);
      }
    };

    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("keyup", onKeyUp, true);
    return () => {
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("keyup", onKeyUp, true);
    };
  }, [capturingKey]);

  const addKeyStep = (key: string, modifiers: KeyBinding["modifiers"], label: string) => {
    setSteps((prev) => [
      ...prev,
      {
        kind: "key",
        key,
        modifiers,
        label,
        action: "tap",
        hold_ms: 35,
      },
    ]);
  };

  const addDelayStep = (ms: number) => {
    const cleanMs = Math.max(1, Math.min(60000, Math.round(ms) || 50));
    setSteps((prev) => [...prev, { kind: "delay", ms: cleanMs }]);
  };

  const moveStep = (index: number, delta: -1 | 1) => {
    const target = index + delta;
    if (target < 0 || target >= steps.length) return;
    setSteps((prev) => {
      const copy = [...prev];
      const [item] = copy.splice(index, 1);
      copy.splice(target, 0, item);
      return copy;
    });
  };

  const removeStep = (index: number) => {
    setSteps((prev) => prev.filter((_, i) => i !== index));
  };

  const updateDelayMs = (index: number, ms: number) => {
    const cleanMs = Math.max(1, Math.min(60000, Math.round(ms) || 1));
    setSteps((prev) =>
      prev.map((s, i) => (i === index && s.kind === "delay" ? { ...s, ms: cleanMs } : s))
    );
  };

  const updateKeyAction = (index: number, action: StepAction) => {
    setSteps((prev) =>
      prev.map((s, i) => (i === index && s.kind === "key" ? { ...s, action } : s))
    );
  };

  const updateKeyHoldMs = (index: number, holdMs: number) => {
    const cleanMs = Math.max(5, Math.min(5000, Math.round(holdMs) || 35));
    setSteps((prev) =>
      prev.map((s, i) =>
        i === index && s.kind === "key" ? { ...s, hold_ms: cleanMs } : s
      )
    );
  };

  const totalDurationMs = steps.reduce((acc, s) => {
    if (s.kind === "delay") return acc + s.ms;
    return acc + (s.action === "tap" ? s.hold_ms : 0);
  }, 0);

  const handleSave = async () => {
    if (steps.length === 0) return;
    await onSave({
      key: "__MACRO__",
      modifiers: [],
      label: `序列(${steps.length}步)`,
      sequence: steps,
    });
    onClose();
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card seq-modal" onClick={(e) => e.stopPropagation()}>
        <div className="seq-header">
          <div>
            <h3>⚡ 编辑动作序列（宏） — {controlName}</h3>
            <p className="muted">
              按顺序自由编排键盘按键、鼠标左右键与精确毫秒延迟（例如：Space → 延迟 50ms → 鼠标左键 → 延迟 80ms → 鼠标右键）。
            </p>
          </div>
          <button type="button" className="btn btn-subtle" onClick={onClose}>
            ✕
          </button>
        </div>

        {/* Add Controls Bar */}
        <div className="seq-toolbar">
          <div className="seq-tool-group">
            {capturingKey ? (
              <div className="seq-capture-inline">
                <span>请直接按键盘键（如 Space、←、⌘C）…</span>
                <button
                  type="button"
                  className="btn btn-subtle"
                  onClick={() => setCapturingKey(false)}
                >
                  取消
                </button>
              </div>
            ) : (
              <button
                type="button"
                className="btn btn-primary"
                disabled={steps.length >= 100}
                onClick={() => setCapturingKey(true)}
              >
                + 录入键盘按键
              </button>
            )}

            {MOUSE_PRESETS.map((m) => (
              <button
                key={m.key}
                type="button"
                className="btn btn-subtle"
                disabled={steps.length >= 100}
                onClick={() => addKeyStep(m.key, [], m.label)}
              >
                + {m.label}
              </button>
            ))}
          </div>

          <div className="seq-tool-group">
            <span className="muted">添加延迟：</span>
            <input
              type="number"
              className="num-input"
              min={1}
              max={60000}
              value={delayInput}
              onChange={(e) => setDelayInput(Number(e.target.value))}
            />
            <span className="muted">ms</span>
            <button
              type="button"
              className="btn btn-subtle"
              disabled={steps.length >= 100}
              onClick={() => addDelayStep(delayInput)}
            >
              + 加延迟
            </button>
            {[30, 50, 100, 200].map((preset) => (
              <button
                key={preset}
                type="button"
                className="btn-chip"
                disabled={steps.length >= 100}
                onClick={() => addDelayStep(preset)}
              >
                +{preset}ms
              </button>
            ))}
          </div>
        </div>

        {/* Step List */}
        <div className="seq-list-wrap">
          {steps.length === 0 ? (
            <div className="seq-empty">
              还没有步骤，点上方「+ 录入键盘按键」「+ 鼠标左键」或「+ 加延迟」开始编排吧！
            </div>
          ) : (
            <ol className="seq-list">
              {steps.map((step, idx) => (
                <li key={idx} className={`seq-item seq-${step.kind}`}>
                  <span className="seq-index">{idx + 1}</span>
                  {step.kind === "delay" ? (
                    <div className="seq-step-body">
                      <span className="seq-delay-tag">⏱ 延迟等待</span>
                      <input
                        type="number"
                        className="num-input"
                        min={1}
                        max={60000}
                        value={step.ms}
                        onChange={(e) => updateDelayMs(idx, Number(e.target.value))}
                      />
                      <span className="muted">毫秒 (ms)</span>
                    </div>
                  ) : (
                    <div className="seq-step-body">
                      <span className="keycap keycap-sm">{step.label}</span>
                      <select
                        className="seq-select"
                        value={step.action}
                        onChange={(e) => updateKeyAction(idx, e.target.value as StepAction)}
                      >
                        <option value="tap">点按（按下并抬起）</option>
                        <option value="down">仅按下</option>
                        <option value="up">仅抬起</option>
                      </select>
                      {step.action === "tap" && (
                        <>
                          <span className="muted">按住</span>
                          <input
                            type="number"
                            className="num-input num-input-sm"
                            min={5}
                            max={5000}
                            value={step.hold_ms}
                            onChange={(e) => updateKeyHoldMs(idx, Number(e.target.value))}
                          />
                          <span className="muted">ms</span>
                        </>
                      )}
                    </div>
                  )}

                  <div className="seq-row-actions">
                    <button
                      type="button"
                      className="btn-icon"
                      disabled={idx === 0}
                      title="上移"
                      onClick={() => moveStep(idx, -1)}
                    >
                      ↑
                    </button>
                    <button
                      type="button"
                      className="btn-icon"
                      disabled={idx === steps.length - 1}
                      title="下移"
                      onClick={() => moveStep(idx, 1)}
                    >
                      ↓
                    </button>
                    <button
                      type="button"
                      className="btn-icon danger"
                      title="删除此步"
                      onClick={() => removeStep(idx)}
                    >
                      ✕
                    </button>
                  </div>
                </li>
              ))}
            </ol>
          )}
        </div>

        {/* Footer */}
        <div className="seq-footer">
          <span className="muted">
            共 <strong>{steps.length}</strong> 步 · 预计耗时约{" "}
            <strong>{totalDurationMs} ms</strong>
          </span>
          <div className="modal-actions">
            {steps.length > 0 && (
              <button
                type="button"
                className="btn btn-subtle btn-danger-text"
                onClick={() => setSteps([])}
              >
                清空步骤
              </button>
            )}
            <button type="button" className="btn btn-subtle" onClick={onClose}>
              取消
            </button>
            <button
              type="button"
              className="btn btn-primary"
              disabled={steps.length === 0}
              onClick={() => void handleSave()}
            >
              保存动作序列
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
