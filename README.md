# 大帅映射（ds-keymap）

> 轻量、直观、隐私优先的跨平台手柄全局键鼠映射工具 —— 让你的手柄随时变身全局键盘与鼠标。

[![Platform](https://img.shields.io/badge/macOS-Apple%20Silicon%20已实测-22c55e)](#平台与架构支持矩阵)
[![Platform](https://img.shields.io/badge/macOS%20Intel%20%7C%20Windows-架构分层预留（待测）-64748b)](#平台与架构支持矩阵)
[![Privacy](https://img.shields.io/badge/隐私安全-默认离线运行%20%7C%20零遥测-38bdf8)](#隐私与安全承诺)

**大帅映射（ds-keymap）** 是一款基于 **Tauri 2 + Rust** 构建的桌面端手柄映射软件。打开软件即可通过扁平化矢量手柄视图直观配置每个按键、摇杆、扳机及背面按键，开启全局映射后，无论切换到游戏、剪辑软件、浏览器还是任意桌面应用，手柄都能像键盘和鼠标一样流畅工作。

### 界面预览（macOS）

![大帅映射 macOS 主界面](docs/images/macos-main.png)

---

## 核心特性

- **所见即所得的扁平化手柄视图**：按手柄任意键、推摇杆或扣扳机，界面对应位置实时亮灯与动态反馈；支持「按手柄键自动选中」，选键 → 敲键盘，两步完成改键。
- **全局生效与显式启停开关**：顶部独立 **「启动映射 / 停止映射」** 开关；停止映射、切换配置、手柄断开或退出软件时自动释放所有挂起按键与鼠标键，杜绝卡键。
- **单键、组合键、鼠标与动作序列（宏）**：
  - 支持单键、修饰组合键（如 `⌘C`、`⇧Tab`）与鼠标左/右/中键快捷绑定；
  - 内置可视化 **「动作序列（宏）编辑器」**，自由编排多步键盘/鼠标操作（点按 / 仅按下 / 仅抬起）与精确毫秒延迟，支持随时中断；
  - 支持 **「设为空（禁用）」**，并可选 **「屏蔽手柄原生信号」**（macOS 独占拦截，防止系统功能键误触发，不支持时自动优雅降级）。
- **背面按键（L4 / R4）与暗号识别**：
  - 原生兼容支持独立 HID 背键位（Button 11/12 等）的手柄；
  - 针对盖世小鸡启明星 2 等蓝牙 Xbox 模式下不发独立背键码的手柄，提供 **「背键暗号识别」** 与 **「实时动作记录条」**，一次配置即可像原生背键一样独立映射且不误触原键。
- **多配置文件与一键迁移**：自带默认配置，支持新建/另存、重命名、删除、一键切换、摇杆死区与扳机阈值调节，并内置 **「一键导出 / 校验导入」**（含 Schema 校验与 1MB 大小限制）；顶部提供手动 **「检查更新」** 按钮，一键联动 GitHub Releases 查看新版本。

---

## 其他 Mac 电脑安装与使用指南

如果你需要把打包好的应用发给其他 Mac 电脑或朋友使用，请直接查阅：

👉 **[其他 Mac 电脑安装与使用指南（docs/MACOS_INSTALL_GUIDE.md）](docs/MACOS_INSTALL_GUIDE.md)**

内含图形化 3 步安装说明（无需命令行）、首次打开隐私拦截处理、辅助功能授权技巧、背键暗号配置及配置文件迁移方法。

---

## 平台与架构支持矩阵

| 平台与架构 | 输入层 | 输出层 | 当前状态 |
| :--- | :--- | :--- | :--- |
| **macOS ARM64**（Apple Silicon） | 原生 `IOKit HID` | 原生 `CoreGraphics CGEvent` | **已真机联调通过** |
| **macOS Intel**（x86_64） | 共用 macOS 适配层 | 共用 macOS 适配层 | 待实机测试 |
| **Windows x64** | 原生 `XInput`（动态加载，预留 DirectInput / HID / GameInput） | 原生免驱 `SendInput` | 已完成适配与云端编译（**待真机实测**） |
| **Windows ARM64** | 分层预留 | 分层预留 | 待评估 / 待测 |

> 说明：项目严格区分已实测平台与预留平台，未经真机验证的平台均明确标注“待测”。

---

## 隐私与安全承诺

- **默认离线、零遥测**：软件平时不发起任何后台网络请求、不收集或上传任何使用数据；仅在用户主动点击顶部 **「检查更新」** 时向 GitHub Releases 公开接口发起一次只读版本查询。
- **权限最小化**：不请求摄像头、麦克风、录屏、定位、通讯录、相册或任意磁盘文件访问权限；仅在点击「启动映射」时按需检测 macOS 辅助功能（Accessibility）权限，未授权时仍可正常进行手柄亮灯测试与键位编排。
- **配置校验与数据隔离**：用户配置文件独立保存于系统应用数据目录（macOS 默认路径：`~/Library/Application Support/com.iveryao.dskeymap/profiles.json`，可通过 `.env` 中的 `DS_KEYMAP_DATA_DIR` 自定义），读写均执行 Schema 校验与 1MB 大小限制，严禁纳入代码仓库。
- **发布构建安全**：Release 构建默认关闭调试符号（`debug = false` / `strip = true`）与前端源码映射（`sourcemap = false`）。

---

## 本地开发与构建

### 环境要求

- **Rust**（stable）
- **Node.js**（推荐 v22 LTS）
- macOS 需安装 Xcode Command Line Tools

### 安装依赖与启动

```bash
# 1. 安装前端依赖（隔离在当前项目内）
npm install

# 2. 启动开发模式
npm run tauri dev
```

### 构建发布包

```bash
# 构建 macOS .app / .dmg（产物位于 src-tauri/target/release/bundle/）
npm run tauri build

# 仅构建 .app 并部署到本机 /Applications/大帅映射.app
npm run tauri build -- --bundles app
bash scripts/install-macos-app.sh
```

> 签名提示：本地打包脚本自动检测本机 macOS 钥匙串中的代码签名证书（默认查找 `ds-keymap Local Dev`，也可通过环境变量 `DS_KEYMAP_SIGN_IDENTITY` 指定），私钥仅保存在系统钥匙串，不入库。

---

## 目录结构

```text
ds-keymap/
├── src/                      # React + TypeScript 前端界面与扁平化手柄 SVG 视图
├── src-tauri/
│   └── src/
│       ├── core/             # 映射引擎、宏序列执行器、本地配置校验存储、审计日志
│       └── platform/
│           ├── macos/        # macOS 原生 IOKit HID / CGEvent / 辅助功能权限实现
│           └── windows/      # Windows 平台分层预留骨架（待实测）
├── scripts/                  # 本地部署辅助脚本
├── docs/                     # 使用与分发文档
├── .env.example              # 可选本地环境变量模板（无真实值）
└── PROGRESS.md               # 项目进度与平台差异账本
```
