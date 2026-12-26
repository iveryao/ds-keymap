import type { KeyBinding, Modifier } from "./types";

const MODIFIER_CODES = new Set([
  "MetaLeft",
  "MetaRight",
  "ControlLeft",
  "ControlRight",
  "AltLeft",
  "AltRight",
  "ShiftLeft",
  "ShiftRight",
]);

const SUPPORTED_KEYS: Record<string, string> = {
  KeyA: "A",
  KeyB: "B",
  KeyC: "C",
  KeyD: "D",
  KeyE: "E",
  KeyF: "F",
  KeyG: "G",
  KeyH: "H",
  KeyI: "I",
  KeyJ: "J",
  KeyK: "K",
  KeyL: "L",
  KeyM: "M",
  KeyN: "N",
  KeyO: "O",
  KeyP: "P",
  KeyQ: "Q",
  KeyR: "R",
  KeyS: "S",
  KeyT: "T",
  KeyU: "U",
  KeyV: "V",
  KeyW: "W",
  KeyX: "X",
  KeyY: "Y",
  KeyZ: "Z",
  Digit0: "0",
  Digit1: "1",
  Digit2: "2",
  Digit3: "3",
  Digit4: "4",
  Digit5: "5",
  Digit6: "6",
  Digit7: "7",
  Digit8: "8",
  Digit9: "9",
  Space: "Space",
  Enter: "Enter",
  Escape: "Esc",
  Tab: "Tab",
  Backspace: "⌫",
  Delete: "Del",
  ArrowUp: "↑",
  ArrowDown: "↓",
  ArrowLeft: "←",
  ArrowRight: "→",
  Home: "Home",
  End: "End",
  PageUp: "PgUp",
  PageDown: "PgDn",
  Minus: "-",
  Equal: "=",
  BracketLeft: "[",
  BracketRight: "]",
  Backslash: "\\",
  Semicolon: ";",
  Quote: "'",
  Comma: ",",
  Period: ".",
  Slash: "/",
  Backquote: "`",
  CapsLock: "Caps",
  F1: "F1",
  F2: "F2",
  F3: "F3",
  F4: "F4",
  F5: "F5",
  F6: "F6",
  F7: "F7",
  F8: "F8",
  F9: "F9",
  F10: "F10",
  F11: "F11",
  F12: "F12",
  Numpad0: "Num0",
  Numpad1: "Num1",
  Numpad2: "Num2",
  Numpad3: "Num3",
  Numpad4: "Num4",
  Numpad5: "Num5",
  Numpad6: "Num6",
  Numpad7: "Num7",
  Numpad8: "Num8",
  Numpad9: "Num9",
  NumpadEnter: "Num↵",
  NumpadAdd: "Num+",
  NumpadSubtract: "Num-",
  NumpadMultiply: "Num*",
  NumpadDivide: "Num/",
  NumpadDecimal: "Num.",
  MetaLeft: "⌘",
  MetaRight: "⌘",
  ControlLeft: "⌃",
  ControlRight: "⌃",
  AltLeft: "⌥",
  AltRight: "⌥",
  ShiftLeft: "⇧",
  ShiftRight: "⇧",
};

const IS_MAC =
  typeof navigator !== "undefined" &&
  /Mac|iPhone|iPad|iPod/i.test(navigator.platform || navigator.userAgent);

const MOD_SYMBOLS: Record<Modifier, string> = IS_MAC
  ? {
      meta: "⌘",
      ctrl: "⌃",
      alt: "⌥",
      shift: "⇧",
    }
  : {
      meta: "Win+",
      ctrl: "Ctrl+",
      alt: "Alt+",
      shift: "Shift+",
    };

export function isModifierCode(code: string): boolean {
  return MODIFIER_CODES.has(code);
}

export function keyboardEventToBinding(e: KeyboardEvent): KeyBinding | null {
  const keyLabel = SUPPORTED_KEYS[e.code];
  if (!keyLabel) {
    return null;
  }

  // Standalone modifier key pressed directly
  if (MODIFIER_CODES.has(e.code)) {
    const standaloneLabel = IS_MAC
      ? keyLabel
      : e.code.startsWith("Meta")
        ? "Win"
        : e.code.startsWith("Control")
          ? "Ctrl"
          : e.code.startsWith("Alt")
            ? "Alt"
            : "Shift";
    return {
      key: e.code,
      modifiers: [],
      label: standaloneLabel,
    };
  }

  const modifiers: Modifier[] = [];
  if (e.metaKey) modifiers.push("meta");
  if (e.ctrlKey) modifiers.push("ctrl");
  if (e.altKey) modifiers.push("alt");
  if (e.shiftKey) modifiers.push("shift");

  const prefix = modifiers.map((m) => MOD_SYMBOLS[m]).join("");
  return {
    key: e.code,
    modifiers,
    label: `${prefix}${keyLabel}`,
  };
}
