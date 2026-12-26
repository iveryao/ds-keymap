# ds-keymap 项目进度账本（PROGRESS.md）

> 最后更新：2026-12-26  
> 项目路径：`~/Documents/ds-keymap`

---

## 【项目目标】

打造跨平台手柄映射软件 **ds-keymap**，支持将各类主流手柄输入（按键、摇杆、扳机等）灵活映射为键鼠操作、组合键与宏，并提供本地预设隔离存储、配置校验与一键备份/迁移能力。目标兼容 macOS（Apple Silicon + Intel）与 Windows（优先 x64，预留 ARM64 兼容评估）。

## 【目标平台与架构兼容矩阵】

| 平台与架构 | 优先级 | 关键输入 / 输出差异点 | 当前状态 |
| :--- | :--- | :--- | :--- |
| **macOS ARM64**（Apple Silicon） | 核心（本机真机联调） | IOKit HID / GameController；键鼠模拟需 Accessibility 与 Input Monitoring 权限 | 待开发（本机为 Mac Studio M4 Max，具备真机联调条件） |
| **macOS Intel**（x86_64） | 兼顾 | 与 ARM64 共用 macOS 适配层，打包需关注 x86_64 / Universal2 产物与依赖兼容 | 待测（本机无真机，代码做架构预留，未实测前不宣称通过） |
| **Windows x64** | 优先 | 需分层兼容 XInput / DirectInput / HID / GameInput，以及 SendInput 与可选虚拟设备驱动差异 | 已完成 XInput + SendInput 代码适配与 GitHub Actions 云端自动打包（待 Windows 真机实测） |
| **Windows ARM64** | 预留评估 | 需评估原生依赖、驱动签名与 x64 模拟层兼容边界 | 待评估 / 待测 |

## 【技术栈与依赖】

- **跨端应用框架**：Tauri 2（`tauri 2` + `React 19` + `TypeScript` + `Vite 6`，发布构建默认关闭 `sourcemap` 与调试符号）
- **手柄输入 API / 协议层**：按平台抽离统一抽象层（`src-tauri/src/platform/`）
  - macOS（已落地）：原生 `IOKit HID` + `CoreFoundation` FFI（`src-tauri/src/platform/macos/hid.rs`），非独占后台监听，支持热插拔与 Xbox `PID 0x02E0` / 新版 Xbox / 通用 HID 手柄
  - Windows（已实现代码，待真机实测）：`src-tauri/src/platform/windows/gamepad.rs`（动态加载系统 `xinput1_4.dll` / `xinput9_1_0.dll`，支持 `XInputGetStateEx` 西瓜键降级，预留 DirectInput / Raw HID / GameInput 扩展点）
- **键鼠 / 虚拟设备模拟方案**：按平台抽离输出层（`KeyOutputBackend` trait）
  - macOS（已落地）：原生 `CoreGraphics CGEvent` 键盘、组合键与鼠标左/右/中键注入（`src-tauri/src/platform/macos/input_sim.rs`），配套辅助功能权限检测（`AXIsProcessTrusted`）与一键打开系统设置
  - Windows（已实现代码，待真机实测）：`src-tauri/src/platform/windows/input_sim.rs`（基于免驱 Win32 `SendInput` 注入键盘/组合键/鼠标点击，不静默提权、不引入虚拟驱动）
- **依赖与锁文件**：前端依赖见 `package.json` / `package-lock.json`，Rust 依赖见 `src-tauri/Cargo.toml` / `src-tauri/Cargo.lock`（本机工具链：Rust `1.101.0`、Node.js `v22.24.0`）

## 【已完成事项】

- **2026-12-26**：在 `~/Documents/ds-keymap` 创建项目目录，完成基线文档与规范文件初始化（`GEMINI.md`、`PROGRESS.md`、`.gitignore`、`README.md`、`.env.example`），统一 UTF-8 编码与 LF 换行。
- **2026-12-26**：初始化本地 Git 仓库（默认分支 `main`），确认 `.gitignore` 生效并完成首次提交（`chore: 初始化项目骨架`）。
- **2026-12-26**：完成 GitHub 私有仓库 `iveryao/ds-keymap` 绑定并推送 `main` 分支（已核验远端 commit `0343692` 与本地一致）。
- **2026-12-26**：完成本机蓝牙手柄（`Xbox Wireless Controller`，VID `0x045E` / PID `0x02E0`）实机探测，验证 macOS `IOKit HID` 与 `GameController` 双链路均可完整识别，并归档硬件参数。
- **2026-12-26**：完成第 1 阶段（MVP）核心开发：
  - 本机安装 Rust `1.101.0` 与 Node.js `v22.24.0`，搭建 Tauri 2 + React/TS 跨平台项目骨架；
  - 落地 macOS 原生 `IOKit HID` 监听、`CGEvent` 全局键盘/组合键注入、`AXIsProcessTrusted` 权限检测与一键跳转系统设置，以及 Windows 平台分层预留骨架；
  - 落地本地独立多配置文件存储（含默认配置、切换/新建/另存/重命名/删除、1MB 大小与 Schema 校验、原子写入）、防卡键自动释放逻辑；
  - 落地扁平化 Xbox 手柄 SVG 实时亮灯界面、按手柄键自动选中与键盘录键交互、顶部显式“启动映射 / 停止映射”开关。
- **2026-12-26**：真机联调迭代升级：
  - 确认实测手柄为 **盖世小鸡启明星 2（GameSir Nova 2 Lite）**（蓝牙 Xbox 模式），归档其 L4/R4 背键硬件宏特性；
  - 界面在手柄图正下方新增「背面按键（左背键 L4 / 右背键 R4）」扁平栏，底层同步兼容 HID 扩展背键位（Button 11/12 或 16/17）；
  - 新增「设为空（禁用）」映射（`__NONE__`）与可选「屏蔽手柄原生信号（macOS 独占拦截，失败自动降级）」开关；
  - 新增「实时动作监视条」（按顺序可视化展示 `M + 背键` 等硬件宏回放序列）与「背键暗号识别」（支持为 L4/R4 录制冷门组合键暗号并跨配置保存，按背键直接点亮 L4/R4 且自动吞掉原始单键不误触）；
  - 预填 L4=`View+L3` / R4=`Menu+R3` 默认暗号并优化两步可视化引导；
  - 新增可视化「动作序列（宏）编辑器」与鼠标左/右/中键模拟（支持键盘/鼠标多步点按/按下/抬起与精确毫秒延迟，支持随时中断并防卡键释放）；
  - 升级 macOS 授权调用标准 `AXIsProcessTrustedWithOptions`，新增 `/Applications/大帅映射.app` 固定部署脚本（[install-macos-app.sh](scripts/install-macos-app.sh)）与本机固定证书签名支持；
  - 完成全仓权限与隐私审计（零联网、零摄像头/麦克风/录屏等私密权限），更换 1024×1024 满铺高清跨端图标集（`.icns` + `.ico` + PNG），并将应用显示名定为「大帅映射」（项目目录与仓库名按铁律保持 `ds-keymap`）；
  - 重写开源对外展示版 `README.md`，新增面向其他 Mac 用户的安装与使用说明 `docs/MACOS_INSTALL_GUIDE.md`，已完成第 1 阶段 Commit & Push（`a94dff0`）；
  - 新增配置「一键导出到桌面」与「校验导入（含 Schema 校验与 1MB 大小限制、覆盖前确认）」功能，满足多台 Mac 间快速备份迁移；版本号升级至 `v1.0.1` 并在主界面展示版本徽章；
  - 新增手动「检查更新」功能（默认离线不主动联网，仅点击按钮时只读查询 GitHub Releases 公开接口并按 URL 白名单跳转下载页）；
  - 完成 Windows x64 原生适配代码（XInput 手柄读取 + Win32 `SendInput` 全局键鼠模拟 + 无黑框更新检查 + Windows 键帽显示适配）并配置 GitHub Actions 云端自动编译打包 `.exe` 流水线（`.github/workflows/build-windows.yml`），明确标注**待 Windows 真机实测**。

## 【当前配置与本地映射方案说明（严禁写明文密钥/Token）】

- **环境变量模板**：见 `.env.example`（仅列出变量名与中文说明，无任何真实值）。本地覆盖使用 `.env`，已由 `.gitignore` 忽略。
- **用户数据隔离**：键位预设、本地数据库、宏录制与导出文件默认独立存放于项目外或被忽略的本地数据目录（如 `data/`、`presets/*.local.*`），严禁纳入 Git 追踪。
- **当前映射方案**：已内置默认配置文件（`default` / `默认配置`，含 A→Space、B→Esc、X→Enter、十字键→方向键、左摇杆→WASD），独立存于系统应用数据目录（或 `DS_KEYMAP_DATA_DIR` 指定路径）的 `profiles.json`，不入 Git；支持切换、新建/另存、重命名、删除与全部清空。
- **本机联调实机手柄档案（已脱敏，不含蓝牙 MAC 明文）**：
  - **设备名 / 分类**：`Xbox Wireless Controller`（实机型号：**盖世小鸡启明星 2 / GameSir Nova 2 Lite**，蓝牙 Xbox 模式；`GCController` 识别为 `Xbox One` / `extendedGamepad`）
  - **连接方式与标识**：蓝牙 `HID ACL`；VID `0x045E`（1118，Microsoft）/ PID `0x02E0`（736）；固件 `1.1.11`（`VersionNumber=283`）；`SerialNumber` 可读取蓝牙 MAC 用于多手柄区分；轮询间隔 `8000 μs`（约 `125 Hz`）
  - **HID 通道详情**：`UsagePage=0x01 / Usage=0x05`（Game Pad）；最大输入包 `16B`、最大输出包 `9B`
    - 摇杆：4 路 16-bit 轴（`0..65535`，`X/Y` 左摇杆 `0x30/0x31`，`Rx/Ry` 右摇杆 `0x33/0x34`）
    - 扳机：2 路 10-bit 轴（`0..1023`，`Z` 左扳机 `0x32`，`Rz` 右扳机 `0x35`）
    - 方向键：4-bit Hat Switch（`Usage 0x39`，值 `1..8` 对应 `0°..315°`）
    - 按键：`ReportID=1` 含 10 个主按钮（`UsagePage=0x09`，`0x01..0x0A`）；`ReportID=2` 单独上报 Xbox Home 键（`UsagePage=0x01`，`Usage=0x85`）
    - 电量通道：`ReportID=4`（`UsagePage=0x06`，`Usage=0x20`，8-bit `0..255`）
    - 震动输出：`ReportID=3`（`UsagePage=0x0F`，9 字节），`CoreHaptics` 支持 4 路独立震动（左/右握把 + 左/右扳机）
  - **无传感器/灯效**：不支持陀螺仪/加速度计（`hasMotion=false`），不支持灯条控制（`hasLight=false`）

## 【权限与安全基线落地状态】

- [x] 项目工作铁律、安全与权限基线写入 `GEMINI.md`
- [x] `.gitignore` 配置完成（覆盖环境变量、密钥证书、构建产物、依赖缓存、本地数据与日志）
- [x] macOS Accessibility 权限按需检测、一键打开系统设置与未授权降级提示（已落地，未授权仍可亮灯测试与改键）
- [ ] Windows 管理员权限与虚拟驱动触发条件/卸载说明（Windows 分层已预留，待实机阶段完善）
- [x] 本地配置文件加载/保存 Schema 校验与 1MB 大小限制（已落地，后续扩展外部文件一键导入导出时复用同一校验器）
- [ ] 本地脚本/插件路径白名单校验（当前未开放脚本/插件扩展，按需预留）
- [x] 发布构建关闭调试符号（`Cargo.toml` `debug=false` / `strip=true`）与源码映射（`vite.config.ts` `sourcemap: false`）
- [x] 模块化内存审计日志（已落地 `core/audit.rs`，一键脱敏文件导出待第 2 阶段补齐）

## 【关键决策】

1. **固定项目根目录**：项目名称固定为 `ds-keymap`，路径固定为 `~/Documents/ds-keymap`。
2. **严守测试边界**：本机仅对 macOS Apple Silicon 做真机联调；Intel Mac 与 Windows 做好平台分层和接口预留，未经实测一律标注“待测”。
3. **编码与换行标准**：全仓统一 UTF-8 与 LF 换行（仅 Windows 批处理脚本按需兼容 CRLF）。
4. **代码与用户数据隔离**：所有用户预设、宏录制、本地库与敏感凭证均不入库。

## 【已踩过的坑】

- **macOS 蓝牙 Xbox（PID `0x02E0` / 固件 `1.1.11`）实机特性记录（2026-12-26）**：
  1. **Xbox Home 键在独立报告通道**：不在主按键 `UsagePage 0x09` 中，而是在 `ReportID=2`（`UsagePage=0x01 / Usage=0x85` System Main Menu）；且系统可能拦截该键拉起游戏/启动台，做映射时需专门兼容。
  2. **电量字段不可强依赖**：`GCController.battery` 实测返回 `level=0.0, state=-1`（未知），虽 HID 层有 `ReportID=4` 电量通道，但 UI 需做好“电量未知”降级显示。
  3. **后台事件监听与设备共存**：使用 `GameController` 时必须开启 `GCController.shouldMonitorBackgroundEvents = true` 才能在切后台后继续接收输入；系统内 `WindowServer` 与第三方外设驱动（如 `logioptionsplus_`）会以非独占模式监听同一 HID 设备，开发时默认非独占读取，仅在用户勾选“屏蔽手柄原生信号”且启动映射时按需尝试 `kIOHIDOptionsTypeSeizeDevice`（失败则优雅回退）。
  4. **盖世小鸡启明星 2 蓝牙 Xbox 模式背键（L4/R4）特性**：在蓝牙 Xbox 模拟模式下（`0x045E/0x02E0`），L4/R4 不发送独立 HID 背键码，而是走手柄机身硬件宏/按键克隆（空背键不发包、已录宏背键会直接回放宏序列）；可在手柄机身通过 `M + 背键`（白灯慢闪后再按一次该背键）清空旧宏或克隆其他键。软件仍预留 L4/R4 入口并兼容支持独立背键 HID 位的手柄。
  5. **Tauri v2 macOS WKWebView `window.confirm/alert` 静默取消陷阱**：macOS WKWebView 默认未挂载 JS 原生 confirm/alert 面板，调用 `window.confirm()` 会直接静默返回 `false` 导致导入/删除操作无反应；已全仓替换为应用内 React 确认弹窗，彻底规避跨平台原生 JS 弹窗差异。

## 【下一步待办】

1. 在 `/Applications/ds-keymap.app` 固定版上实机验收：动作序列（含毫秒延迟 + 鼠标左右键）、L4/R4 背键暗号触发与全局映射开关。
2. 根据验收反馈完善第 2 阶段：摇杆模拟鼠标指针移动/滚轮、预设文件一键导入导出备份、脱敏审计日志导出。
3. 待用户确认后，将当前里程碑代码 Commit & Push 至 GitHub 私有仓库。

## 【打包与分发注意事项】

- **macOS（ARM64 / Intel）**：
  - 区分 Apple Silicon（`arm64`）与 Intel（`x86_64`）或 Universal2 打包产物；Intel 产物需在真机验证前标注待测。
  - 正式签名与公证所需证书/口令必须通过环境变量或系统钥匙串注入，严禁写入仓库。
  - 分发说明需清楚引导用户授予辅助功能与输入监控权限，并说明未授权时的受限行为。
- **Windows（x64 / ARM64）**：
  - 优先保证 `x64` 打包流程清晰，同时评估 `ARM64` 依赖与原生模块兼容情况。
  - 区分 XInput / DirectInput / HID / GameInput 的系统兼容差异；若涉及虚拟手柄驱动，必须明确触发条件、管理员权限提示及完整卸载步骤。
- **通用发布安全**：
  - 发布构建默认剥离/关闭调试符号（`.dSYM`、`.pdb`）、源码映射（`.map`）及敏感调试日志。
  - 所有打包产物（`.app`、`.dmg`、`.exe`、`.msi`、`build/`、`dist/` 等）均由 `.gitignore` 忽略，禁止提交进仓库。
