export type ControlId =
  | "a"
  | "b"
  | "x"
  | "y"
  | "lb"
  | "rb"
  | "lt"
  | "rt"
  | "view"
  | "menu"
  | "home"
  | "l3"
  | "r3"
  | "dpad_up"
  | "dpad_down"
  | "dpad_left"
  | "dpad_right"
  | "ls_up"
  | "ls_down"
  | "ls_left"
  | "ls_right"
  | "rs_up"
  | "rs_down"
  | "rs_left"
  | "rs_right"
  | "back_left"
  | "back_right";

export const DISABLED_KEY_CODE = "__NONE__";
export const MACRO_KEY_CODE = "__MACRO__";

export type Modifier = "meta" | "ctrl" | "alt" | "shift";

export type StepAction = "tap" | "down" | "up";

export type MacroStep =
  | {
      kind: "key";
      key: string;
      modifiers: Modifier[];
      label: string;
      action: StepAction;
      hold_ms: number;
    }
  | {
      kind: "delay";
      ms: number;
    };

export interface KeyBinding {
  key: string;
  modifiers: Modifier[];
  label: string;
  sequence?: MacroStep[];
}

export interface MappingProfile {
  id: string;
  name: string;
  deadzone: number;
  triggerThreshold: number;
  blockNativeInput: boolean;
  bindings: Partial<Record<ControlId, KeyBinding>>;
  updatedAt: number;
}

export interface ProfilesStore {
  schemaVersion: number;
  activeProfileId: string;
  profiles: MappingProfile[];
  backTriggers?: Partial<Record<ControlId, ControlId[]>>;
}

export interface ControllerInfo {
  connected: boolean;
  name: string;
  vendorId: number;
  productId: number;
  transport: string;
}

export interface LiveControllerState {
  controller: ControllerInfo;
  pressed: ControlId[];
  leftStick: [number, number];
  rightStick: [number, number];
  leftTrigger: number;
  rightTrigger: number;
  mappingActive: boolean;
  lastTriggered: ControlId | null;
  newlyPressed?: ControlId[];
}

export interface PermissionStatus {
  accessibilityGranted: boolean;
  platform: string;
  hint: string;
}

export interface UpdateCheckResult {
  currentVersion: string;
  latestVersion: string | null;
  hasUpdate: boolean;
  releaseUrl: string;
  releaseNotes: string;
  message: string;
}

export interface BootstrapPayload {
  appVersion: string;
  store: ProfilesStore;
  mappingActive: boolean;
  permission: PermissionStatus;
  liveState: LiveControllerState;
  dataDir: string;
}

export const CONTROL_META: Record<
  ControlId,
  { name: string; short: string; group: string }
> = {
  a: { name: "A 键", short: "A", group: "主按键" },
  b: { name: "B 键", short: "B", group: "主按键" },
  x: { name: "X 键", short: "X", group: "主按键" },
  y: { name: "Y 键", short: "Y", group: "主按键" },
  lb: { name: "左肩键 LB", short: "LB", group: "肩键与扳机" },
  rb: { name: "右肩键 RB", short: "RB", group: "肩键与扳机" },
  lt: { name: "左扳机 LT", short: "LT", group: "肩键与扳机" },
  rt: { name: "右扳机 RT", short: "RT", group: "肩键与扳机" },
  view: { name: "视图键 View", short: "View", group: "功能键" },
  menu: { name: "菜单键 Menu", short: "Menu", group: "功能键" },
  home: { name: "Xbox 西瓜键", short: "Home", group: "功能键" },
  l3: { name: "左摇杆下压 L3", short: "L3", group: "摇杆" },
  r3: { name: "右摇杆下压 R3", short: "R3", group: "摇杆" },
  dpad_up: { name: "十字键 ↑", short: "↑", group: "十字键" },
  dpad_down: { name: "十字键 ↓", short: "↓", group: "十字键" },
  dpad_left: { name: "十字键 ←", short: "←", group: "十字键" },
  dpad_right: { name: "十字键 →", short: "→", group: "十字键" },
  ls_up: { name: "左摇杆 ↑", short: "LS↑", group: "摇杆" },
  ls_down: { name: "左摇杆 ↓", short: "LS↓", group: "摇杆" },
  ls_left: { name: "左摇杆 ←", short: "LS←", group: "摇杆" },
  ls_right: { name: "左摇杆 →", short: "LS→", group: "摇杆" },
  rs_up: { name: "右摇杆 ↑", short: "RS↑", group: "摇杆" },
  rs_down: { name: "右摇杆 ↓", short: "RS↓", group: "摇杆" },
  rs_left: { name: "右摇杆 ←", short: "RS←", group: "摇杆" },
  rs_right: { name: "右摇杆 →", short: "RS→", group: "摇杆" },
  back_left: { name: "左背键 L4", short: "L4", group: "背面按键" },
  back_right: { name: "右背键 R4", short: "R4", group: "背面按键" },
};
