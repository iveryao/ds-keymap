import React, { useState } from "react";
import {
  CONTROL_META,
  DISABLED_KEY_CODE,
  MACRO_KEY_CODE,
  type ControlId,
  type KeyBinding,
} from "../types";

export interface ActionFeedItem {
  id: number;
  text: string;
}

interface XboxControllerSvgProps {
  pressed: Set<ControlId>;
  selected: ControlId | null;
  bindings: Partial<Record<ControlId, KeyBinding>>;
  backTriggers: Partial<Record<ControlId, ControlId[]>>;
  actionFeed: ActionFeedItem[];
  onClearFeed: () => void;
  leftStick: [number, number];
  rightStick: [number, number];
  leftTrigger: number;
  rightTrigger: number;
  onSelect: (control: ControlId) => void;
}

export const XboxControllerSvg: React.FC<XboxControllerSvgProps> = ({
  pressed,
  selected,
  bindings,
  backTriggers,
  actionFeed,
  onClearFeed,
  leftStick,
  rightStick,
  leftTrigger,
  rightTrigger,
  onSelect,
}) => {
  const [showBackHelp, setShowBackHelp] = useState(false);

  const btnClass = (id: ControlId, extra = "") => {
    const parts = ["pad-ctrl", extra];
    if (pressed.has(id)) parts.push("is-pressed");
    if (selected === id) parts.push("is-selected");
    const b = bindings[id];
    if (b) {
      parts.push(b.key === DISABLED_KEY_CODE ? "is-disabled-bind" : "has-binding");
    }
    return parts.filter(Boolean).join(" ");
  };

  const badge = (id: ControlId) => {
    const b = bindings[id];
    if (!b) return null;
    if (b.key === DISABLED_KEY_CODE) return "⊘空";
    if (b.key === MACRO_KEY_CODE) return `⚡${b.sequence?.length ?? 0}步`;
    return b.label.length > 5 ? `${b.label.slice(0, 5)}…` : b.label;
  };

  const lsX = 196 + leftStick[0] * 18;
  const lsY = 236 + leftStick[1] * 18;
  const rsX = 486 + rightStick[0] * 18;
  const rsY = 330 + rightStick[1] * 18;

  const ltFillWidth = Math.round(Math.max(0, Math.min(1, leftTrigger)) * 108);
  const rtFillWidth = Math.round(Math.max(0, Math.min(1, rightTrigger)) * 108);

  return (
    <div className="controller-stage">
      <svg
        viewBox="0 0 760 510"
        className="controller-svg"
        role="img"
        aria-label="Xbox 扁平化手柄映射视图"
      >
        {/* Top Triggers: LT & RT */}
        <g className={btnClass("lt")} onClick={() => onSelect("lt")}>
          <rect x="132" y="24" width="114" height="36" rx="12" className="ctrl-shape trigger-bg" />
          {ltFillWidth > 0 && (
            <rect
              x="135"
              y="27"
              width={ltFillWidth}
              height="30"
              rx="9"
              className="trigger-fill"
            />
          )}
          <text x="189" y="47" className="ctrl-label">
            LT {badge("lt") ? `· ${badge("lt")}` : ""}
          </text>
        </g>

        <g className={btnClass("rt")} onClick={() => onSelect("rt")}>
          <rect x="514" y="24" width="114" height="36" rx="12" className="ctrl-shape trigger-bg" />
          {rtFillWidth > 0 && (
            <rect
              x={517 + (108 - rtFillWidth)}
              y="27"
              width={rtFillWidth}
              height="30"
              rx="9"
              className="trigger-fill"
            />
          )}
          <text x="571" y="47" className="ctrl-label">
            RT {badge("rt") ? `· ${badge("rt")}` : ""}
          </text>
        </g>

        {/* Bumpers: LB & RB */}
        <g className={btnClass("lb")} onClick={() => onSelect("lb")}>
          <path
            d="M 122 104 C 132 76, 178 72, 248 76 L 254 106 L 122 114 Z"
            className="ctrl-shape bumper-shape"
          />
          <text x="188" y="98" className="ctrl-label">
            LB {badge("lb") ? `· ${badge("lb")}` : ""}
          </text>
        </g>

        <g className={btnClass("rb")} onClick={() => onSelect("rb")}>
          <path
            d="M 638 104 C 628 76, 582 72, 512 76 L 506 106 L 638 114 Z"
            className="ctrl-shape bumper-shape"
          />
          <text x="572" y="98" className="ctrl-label">
            RB {badge("rb") ? `· ${badge("rb")}` : ""}
          </text>
        </g>

        {/* Flat Controller Body Silhouette */}
        <path
          d="M 192 106
             C 242 98, 294 114, 380 114
             C 466 114, 518 98, 568 106
             C 634 116, 668 176, 686 254
             C 706 340, 706 438, 650 462
             C 602 482, 566 424, 534 388
             C 514 366, 488 358, 380 358
             C 272 358, 246 366, 226 388
             C 194 424, 158 482, 110 462
             C 54 438, 54 340, 74 254
             C 92 176, 126 116, 192 106 Z"
          className="controller-body"
        />

        {/* Subtle Inner Contour */}
        <path
          d="M 218 134 C 266 128, 314 138, 380 138 C 446 138, 494 128, 542 134"
          className="controller-seam"
        />

        {/* Center Home (Xbox Guide), View, Menu */}
        <g className={btnClass("home")} onClick={() => onSelect("home")}>
          <circle cx="380" cy="172" r="24" className="ctrl-shape home-shape" />
          <path d="M 370 163 L 390 181 M 390 163 L 370 181" className="home-x" />
          {badge("home") && (
            <text x="380" y="210" className="ctrl-subbadge">
              {badge("home")}
            </text>
          )}
        </g>

        <g className={btnClass("view")} onClick={() => onSelect("view")}>
          <circle cx="326" cy="230" r="16" className="ctrl-shape small-btn" />
          <rect x="319" y="225" width="9" height="7" rx="1.5" className="icon-stroke" />
          <rect x="324" y="229" width="9" height="7" rx="1.5" className="icon-stroke" />
          <text x="326" y="261" className="ctrl-subbadge">
            {badge("view") ?? "View"}
          </text>
        </g>

        <g className={btnClass("menu")} onClick={() => onSelect("menu")}>
          <circle cx="434" cy="230" r="16" className="ctrl-shape small-btn" />
          <line x1="427" y1="225" x2="441" y2="225" className="icon-stroke" />
          <line x1="427" y1="230" x2="441" y2="230" className="icon-stroke" />
          <line x1="427" y1="235" x2="441" y2="235" className="icon-stroke" />
          <text x="434" y="261" className="ctrl-subbadge">
            {badge("menu") ?? "Menu"}
          </text>
        </g>

        {/* Left Stick (Base + 4 Directions + L3 Press) */}
        <g className="stick-cluster">
          <circle cx="196" cy="236" r="54" className="stick-well" />
          {/* 4 directional clickable arcs/pads */}
          <g className={btnClass("ls_up")} onClick={() => onSelect("ls_up")}>
            <rect x="176" y="164" width="40" height="22" rx="8" className="ctrl-shape dir-pill" />
            <text x="196" y="179" className="ctrl-tiny">
              {badge("ls_up") ?? "↑"}
            </text>
          </g>
          <g className={btnClass("ls_down")} onClick={() => onSelect("ls_down")}>
            <rect x="176" y="286" width="40" height="22" rx="8" className="ctrl-shape dir-pill" />
            <text x="196" y="301" className="ctrl-tiny">
              {badge("ls_down") ?? "↓"}
            </text>
          </g>
          <g className={btnClass("ls_left")} onClick={() => onSelect("ls_left")}>
            <rect x="108" y="225" width="38" height="22" rx="8" className="ctrl-shape dir-pill" />
            <text x="127" y="240" className="ctrl-tiny">
              {badge("ls_left") ?? "←"}
            </text>
          </g>
          <g className={btnClass("ls_right")} onClick={() => onSelect("ls_right")}>
            <rect x="246" y="225" width="38" height="22" rx="8" className="ctrl-shape dir-pill" />
            <text x="265" y="240" className="ctrl-tiny">
              {badge("ls_right") ?? "→"}
            </text>
          </g>
          {/* Moving stick cap = L3 */}
          <g className={btnClass("l3")} onClick={() => onSelect("l3")}>
            <circle cx={lsX} cy={lsY} r="28" className="ctrl-shape stick-cap" />
            <text x={lsX} y={lsY + 4} className="ctrl-label-sm">
              {badge("l3") ?? "L3"}
            </text>
          </g>
        </g>

        {/* D-Pad */}
        <g className="dpad-cluster">
          <circle cx="282" cy="336" r="46" className="dpad-well" />
          <g className={btnClass("dpad_up")} onClick={() => onSelect("dpad_up")}>
            <rect x="267" y="294" width="30" height="30" rx="6" className="ctrl-shape dpad-key" />
            <text x="282" y="313" className="ctrl-tiny">
              {badge("dpad_up") ?? "↑"}
            </text>
          </g>
          <g className={btnClass("dpad_down")} onClick={() => onSelect("dpad_down")}>
            <rect x="267" y="348" width="30" height="30" rx="6" className="ctrl-shape dpad-key" />
            <text x="282" y="367" className="ctrl-tiny">
              {badge("dpad_down") ?? "↓"}
            </text>
          </g>
          <g className={btnClass("dpad_left")} onClick={() => onSelect("dpad_left")}>
            <rect x="240" y="321" width="30" height="30" rx="6" className="ctrl-shape dpad-key" />
            <text x="255" y="340" className="ctrl-tiny">
              {badge("dpad_left") ?? "←"}
            </text>
          </g>
          <g className={btnClass("dpad_right")} onClick={() => onSelect("dpad_right")}>
            <rect x="294" y="321" width="30" height="30" rx="6" className="ctrl-shape dpad-key" />
            <text x="309" y="340" className="ctrl-tiny">
              {badge("dpad_right") ?? "→"}
            </text>
          </g>
          <rect x="269" y="323" width="26" height="26" rx="4" className="dpad-center" />
        </g>

        {/* Face Buttons: Y, X, B, A */}
        <g className={btnClass("y", "face-y")} onClick={() => onSelect("y")}>
          <circle cx="564" cy="184" r="24" className="ctrl-shape face-btn" />
          <text x="564" y="182" className="face-letter">
            Y
          </text>
          {badge("y") && (
            <text x="564" y="198" className="face-bind">
              {badge("y")}
            </text>
          )}
        </g>

        <g className={btnClass("x", "face-x")} onClick={() => onSelect("x")}>
          <circle cx="514" cy="234" r="24" className="ctrl-shape face-btn" />
          <text x="514" y="232" className="face-letter">
            X
          </text>
          {badge("x") && (
            <text x="514" y="248" className="face-bind">
              {badge("x")}
            </text>
          )}
        </g>

        <g className={btnClass("b", "face-b")} onClick={() => onSelect("b")}>
          <circle cx="614" cy="234" r="24" className="ctrl-shape face-btn" />
          <text x="614" y="232" className="face-letter">
            B
          </text>
          {badge("b") && (
            <text x="614" y="248" className="face-bind">
              {badge("b")}
            </text>
          )}
        </g>

        <g className={btnClass("a", "face-a")} onClick={() => onSelect("a")}>
          <circle cx="564" cy="284" r="24" className="ctrl-shape face-btn" />
          <text x="564" y="282" className="face-letter">
            A
          </text>
          {badge("a") && (
            <text x="564" y="298" className="face-bind">
              {badge("a")}
            </text>
          )}
        </g>

        {/* Right Stick (Base + 4 Directions + R3 Press) */}
        <g className="stick-cluster">
          <circle cx="486" cy="330" r="50" className="stick-well" />
          <g className={btnClass("rs_up")} onClick={() => onSelect("rs_up")}>
            <rect x="466" y="264" width="40" height="20" rx="7" className="ctrl-shape dir-pill" />
            <text x="486" y="278" className="ctrl-tiny">
              {badge("rs_up") ?? "↑"}
            </text>
          </g>
          <g className={btnClass("rs_down")} onClick={() => onSelect("rs_down")}>
            <rect x="466" y="376" width="40" height="20" rx="7" className="ctrl-shape dir-pill" />
            <text x="486" y="390" className="ctrl-tiny">
              {badge("rs_down") ?? "↓"}
            </text>
          </g>
          <g className={btnClass("rs_left")} onClick={() => onSelect("rs_left")}>
            <rect x="404" y="320" width="36" height="20" rx="7" className="ctrl-shape dir-pill" />
            <text x="422" y="334" className="ctrl-tiny">
              {badge("rs_left") ?? "←"}
            </text>
          </g>
          <g className={btnClass("rs_right")} onClick={() => onSelect("rs_right")}>
            <rect x="532" y="320" width="36" height="20" rx="7" className="ctrl-shape dir-pill" />
            <text x="550" y="334" className="ctrl-tiny">
              {badge("rs_right") ?? "→"}
            </text>
          </g>
          <g className={btnClass("r3")} onClick={() => onSelect("r3")}>
            <circle cx={rsX} cy={rsY} r="26" className="ctrl-shape stick-cap" />
            <text x={rsX} y={rsY + 4} className="ctrl-label-sm">
              {badge("r3") ?? "R3"}
            </text>
          </g>
        </g>
      </svg>

      {/* Back Paddles Strip (below controller, no extra body graphic) */}
      <div className="back-buttons-bar">
        <span className="back-bar-title">背面按键</span>
        {(["back_left", "back_right"] as const).map((id) => {
          const isPressed = pressed.has(id);
          const isSelected = selected === id;
          const b = bindings[id];
          const isDisabledBind = b?.key === DISABLED_KEY_CODE;
          const chord = backTriggers[id];
          const chordLabel =
            chord && chord.length > 0
              ? chord.map((c) => CONTROL_META[c].short).join("+")
              : null;
          const label = id === "back_left" ? "左背键 L4" : "右背键 R4";
          const classes = [
            "back-paddle-btn",
            isPressed ? "is-pressed" : "",
            isSelected ? "is-selected" : "",
            b ? (isDisabledBind ? "is-disabled-bind" : "has-binding") : "",
          ]
            .filter(Boolean)
            .join(" ");
          return (
            <button
              key={id}
              type="button"
              className={classes}
              onClick={() => onSelect(id)}
            >
              <span className="back-paddle-name">{label}</span>
              {chordLabel ? (
                <span className="back-paddle-chord">已配暗号 {chordLabel}</span>
              ) : (
                <span className="back-paddle-chord is-unset">未设暗号</span>
              )}
              <span className="back-paddle-bind">
                {b ? (isDisabledBind ? "⊘ 空（禁用）" : `→ ${b.label}`) : "未映射"}
              </span>
            </button>
          );
        })}
        <button
          type="button"
          className="btn-help-pill"
          onClick={() => setShowBackHelp((v) => !v)}
        >
          {showBackHelp ? "收起说明" : "？背键怎么用"}
        </button>
      </div>

      {showBackHelp && (
        <div className="back-help-card">
          <div className="back-help-title">三步搞定背面按键（以盖世小鸡启明星 2 为例）</div>
          <ol className="back-help-steps">
            <li>
              <strong>手柄录暗号（只需一次）：</strong>
              左背键录 <code>View + L3</code>，右背键录 <code>Menu + R3</code>（你已完成这步！）。
            </li>
            <li>
              <strong>按背键验证亮灯：</strong>
              现在直接按一下手柄左/右背键，上方对应的 <strong>左背键 L4 / 右背键 R4</strong> 亮绿灯，就说明软件已成功认出它！
            </li>
            <li>
              <strong>自由设键盘映射：</strong>
              点选 L4 或 R4，在右侧点「按下键盘设置映射」敲目标键（或设为空），以后所有改键都在软件里一键完成，不用再碰手柄 M 键。
            </li>
          </ol>
        </div>
      )}

      {/* Live Action Sequence Monitor */}
      <div className="action-monitor-bar">
        <span className="back-bar-title">实时动作记录</span>
        <div className="action-feed-track">
          {actionFeed.length === 0 ? (
            <span className="action-feed-empty">
              按手柄任意键或 M+背键 录制的动作会按顺序显示在这里
            </span>
          ) : (
            actionFeed.map((item, idx) => (
              <React.Fragment key={item.id}>
                {idx > 0 && <span className="action-arrow">→</span>}
                <span className="action-chip">{item.text}</span>
              </React.Fragment>
            ))
          )}
        </div>
        {actionFeed.length > 0 && (
          <button type="button" className="btn-link" onClick={onClearFeed}>
            清空
          </button>
        )}
      </div>

      <div className="stage-legend">
        <span>
          <i className="dot dot-pressed" /> 按下亮起
        </span>
        <span>
          <i className="dot dot-selected" /> 当前选中
        </span>
        <span>
          <i className="dot dot-bound" /> 已设映射
        </span>
        <span>
          <i className="dot dot-disabled" /> 设为空（禁用）
        </span>
      </div>
    </div>
  );
};
