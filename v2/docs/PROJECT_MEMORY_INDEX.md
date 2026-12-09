# 创作工具箱 v2 · 项目记忆与目录索引（Project Memory & Directory Index）

> **用途**：本文件是「创作工具箱 v2（Creative Toolbox v2）」的全局记忆锚点与目录导航总索引，面向开发者与跨端 AI Agent（macOS / Windows）。任何新会话或交接任务开始前，优先阅读本文档即可在 1 分钟内掌握完整架构、目录定位、状态文件、核心红线与校验入口。  
> **同步基线**：`origin/main` @ `08f8438`（双平台 CI `macos-latest` + `windows-latest` 全绿）  
> **技术栈**：Tauri 2 + Rust Workspace（11 Core Crates + Desktop Shell）+ React 19 + TypeScript + Vite 6 + Tailwind CSS + macOS 原生 C++17 Illustrator `.aip` 扩展  
> **开源协议**：MIT

---

## 1. 仓库分支与硬性红线（所有 Agent 必守）

### 分支地图
- `main`：v2 唯一产品主干（macOS + Windows 双端桌面应用与全部自动化 CI）。
- `legacy/v0.10`：旧版 Python 工具箱历史归档分支（冻结维护）。
- `codex/autosave-lite` / `codex/autosave-lite-handoff`：独立轻量版 Autosave Lite 参考分支。

### 6 条不可违背的工程红线
1. **工作边界**：所有 v2 开发与修改严格限制在 `v2/` 目录内，绝不改动 `v2/` 以外的旧版 Python v0.10 历史文件。
2. **Windows 产品边界**：Windows 端明确**排除** `CC Switch`、`Cockpit Tools` 及「环境启动 → 工具联动」（落地在 `core-system/src/telemetry.rs`、`core-launcher/src/discovery.rs`、`src-tauri/src/commands.rs`、`TimezoneLauncherView.tsx`）。
3. **极简托盘原则**：仅保留 `setup_minimal_tray`（打开主窗口 / 切换 AI 悬浮窗 / 切换设备监测 HUD / 退出），绝不引入状态栏常驻数值轮询。
4. **Windows 零黑窗弹窗**：所有 Windows 子进程调用（`std::process::Command` / `tokio::process::Command`）必须附加 `.creation_flags(0x0800_0000)`（`CREATE_NO_WINDOW`）；高频硬件监测与防休眠已改为纯 Rust 原生 Win32 FFI，避免轮询启动 PowerShell / `tasklist.exe`。
5. **离线构建与严格零警告**：保持 `v2/Cargo.lock` 可通过 `cargo test --workspace --locked --offline`；提交前必须通过 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo clippy --workspace --lib --bins -- -D warnings`、前端 `typecheck + build` 与全部 Node 单测。
6. **隐私与安全**：严禁将个人服务器 IP、API Key、用户真实路径或未脱敏路径提交到 Git 仓库。

---

## 2. 顶层目录树与职责索引

```text
creative-toolbox/
├── .github/workflows/
│   ├── ci-v2.yml                     # 主干双端 CI（macos-latest + windows-latest）
│   ├── release-v2.yml                # Tag 触发双端构建与 GitHub Release 发布
│   ├── v2-windows-candidate.yml      # Windows NSIS 候选包验证工作流
│   └── build.yml                     # 历史构建配置
└── v2/                               # ★ v2 核心工程根目录
    ├── Cargo.toml / Cargo.lock       # Rust Workspace 配置（11 crates + desktop）
    ├── package.json / pnpm-workspace.yaml
    ├── apps/desktop/                 # Tauri 2 桌面客户端（React 前端 + Rust 宿主）
    ├── crates/                       # 11 个领域解耦的纯 Rust 核心库
    ├── docs/                         # 架构文档、审阅记录、移交清单与 AI 专家知识库
    │   └── grid-systems/             # 权威《平面设计网格系统知识库》（5 篇，AI 自动检索）
    ├── native-extensions/
    │   └── illustrator-aip/          # macOS 原生 C++17 Illustrator 插件（转曲文字还原 + 原生守护）
    ├── plugins/                      # 随包内置的 4 个开箱即用插件清单
    ├── templates/                    # 随包内置的 3 个一键安装扩展模板（OxiPNG / FFmpeg GIF / AI 画板整理）
    ├── registry/                     # 外部工具清单与扩展市场索引 JSON
    ├── sdk/                          # 插件与注册表 JSON Schema 规范
    ├── scripts/                      # 插件校验、脚手架、发布打包、宝塔同步与 Node 单元测试
    └── promo/                        # 宣传片与 Retina 封面工程（仅本地宣发素材，不随客户端打包）
```

---

## 3. Rust 后端 11 个 Core Crate 索引

| Crate | 目录 | 核心职责与关键实现 |
| --- | --- | --- |
| **core-system** | `v2/crates/core-system/src/` | 硬件与系统遥测（`telemetry.rs`：macOS `sysctl`/`vm_stat`/`df -Pk`/`ioreg`；Windows 纯原生 Win32 `kernel32`+`advapi32`+`iphlpapi` FFI + 并行 `nvidia-smi` + 多硬盘枚举 + 双显卡拓扑识别）、创作时长与护眼休息（`activity.rs`）、跨平台桌面快捷方式（`shortcut.rs`） |
| **core-autosave** | `v2/crates/core-autosave/src/` | 跨平台原生闲时无感自动保存守护引擎（`idle_engine.rs`：Win32 `GetLastInputInfo`/`GetForegroundWindow`/`GetAsyncKeyState`/`SendInput` + macOS `CoreGraphics`/`AX`，含事件持久化、防重发去重、防抢笔避让）、L0–L3 三级落盘核验与严格 `mtime` 重开核验（`lib.rs`） |
| **core-fonts** | `v2/crates/core-fonts/src/` | 本地字体目录扫描、SFNT 字体表解析（`sfnt.rs`）、字形索引导出（供 `.aip` 桥接）、macOS `CTFontManager` 与 Windows `AddFontResourceExW` 临时激活/退出卸载（`activation.rs`） |
| **core-toolkit** | `v2/crates/core-toolkit/src/` | 剪贴板历史/链接净化/文本片段（`clipboard.rs`）、素材暂存架（`shelf.rs`）、屏幕取色与 CMYK/RGB/HSL（`color.rs`：Windows Per-Monitor V2 虚拟桌面吸管 / macOS 取色）、离线本地 OCR 与二维码识别（`ocr.rs`：macOS Vision / Windows `ms-screenclip:` + WinRT）、残留扫描/端口治理/Winget-Brew 更新检查（`maintenance.rs`） |
| **core-cleaner** | `v2/crates/core-cleaner/src/` | 创作软件缓存安全扫描（Adobe / Figma / 剪映 / 临时目录），严格白名单路径校验与移入系统回收站（macOS Finder / Windows Shell 回收站可还原，含 DOS/UNC 路径规范化） |
| **core-assistant** | `v2/crates/core-assistant/src/` | BYOK DeepSeek / OpenAI 兼容流式 SSE 对话、API Key 掩码保护、自动递归索引 `v2/docs/**/*.md`（含 `grid-systems/` 权威知识库）与内置插件清单的本地中英双语检索增强（RAG） |
| **core-launcher** | `v2/crates/core-launcher/src/` | 应用与外部账号工具探测（`discovery.rs`）、隔离时区（`TZ`）与环境变量配置（`profile.rs`）、执行前预检与带指纹确认的安全 Hook 运行器（`runner.rs`） |
| **core-plugin** | `v2/crates/core-plugin/src/` | 插件清单校验（防路径穿越）、插件注册表扫描、带损坏备份自愈的原子 JSON 状态存储（`storage.rs`）与多进程数据目录锁 |
| **core-runtime** | `v2/crates/core-runtime/src/` | 内置引擎（图像格式转换 / VTracer 矢量转 SVG / 图像体检）与外部 CLI 引擎（`ffmpeg` / `oxipng` 等）探测、安全下载校验（SHA-256 + Zip-Slip 防护）、超时/取消可控子进程执行（`process.rs`） |
| **core-updater** | `v2/crates/core-updater/src/` | GitHub Releases 主源 + 宝塔镜像备用源（`https://toolbox.nichuan.shop/updates/latest.json`）双平台在线更新客户端（`client.rs`）、流式 SHA-256 校验、macOS `.app` 回滚替换与 Windows NSIS/MSI 安装器拉起（`installer.rs`）、`.aip` 同步检测（`aip_sync.rs`） |
| **desktop shell** | `v2/apps/desktop/src-tauri/src/` | `lib.rs`（极简托盘、macOS Carbon `⌥⌘J/H` 与 Windows `Ctrl+Alt+J/H` 全局热键、全部 Tauri Command 注册）、`commands.rs`（IPC 路由与后台工作线程管理）、`keep_awake.rs`（macOS `caffeinate` / Windows 原生 Win32 `SetThreadExecutionState` 线程）、`tauri.conf.json`（打包 `docs/`、`plugins/`、`registry/`、`templates/`） |

---

## 4. 前端页面、功能模块与工具库索引（`v2/apps/desktop/src/`）

### 一级导航页面（`pages/`）
| 页面 | 路径 | 承载子模块 |
| --- | --- | --- |
| 工作台 | `pages/WorkbenchPage.tsx` | 独立 CPU/GPU/显存监测、全部硬盘与分区卡片、网速与高负载进程、创作时长与护眼提醒、储存清理、系统维护、一键桌面快捷方式 |
| 设计辅助 | `pages/DesignHubPage.tsx` | 闲时自动保存与核验、字体管理、Illustrator 转曲还原（macOS 专属标注）、效率百宝箱 |
| AI 效率 | `pages/AiHubPage.tsx` | 时区与环境启动器、内置智能助手（BYOK） |
| 插件运行 | `pages/PluginRunnerPage.tsx` | 拖放文件批处理运行器、Schema 动态参数表单、实时进度与取消 |
| 外部工具 | `pages/ExternalHubPage.tsx` | 常用设计/AI 外部工具探测与一键启动（Windows 排除切号工具） |
| 扩展与引擎 | `pages/ExtensionsHubPage.tsx` + `MarketplacePage.tsx` + `RuntimesPage.tsx` | 插件管理、官方模板一键安装市场、CLI 引擎路径管理、双源软件更新 |

### 核心领域视图（`features/`）与悬浮窗
- **自动保存**：`features/autosave/AutosaveGuardView.tsx`
- **字体管理**：`features/fonts/FontShelfView.tsx`（含 `IntersectionObserver` 视区懒加载未安装字体 `FontFace` 真字形预览、最多 8 款驻留、授权清单 Markdown 导出）
- **转曲还原**：`features/recovery/IllustratorRecoveryView.tsx`
- **效率百宝箱**：`features/toolkit/UtilityToolkitView.tsx`（剪贴板/链接净化/片段、素材暂存架、取色器、离线 OCR）+ `features/toolkit/LayoutGridCalculator.tsx`（交互式版面网格系统分割计算器，支持 Illustrator `.jsx` / 矢量 `.svg` 原生保存导出、CSS Grid 与坐标清单）
- **储存清理与维护**：`features/cleaner/StorageCleanerView.tsx`、`features/maintenance/SystemMaintenanceView.tsx`
- **时区启动**：`features/timezone/TimezoneLauncherView.tsx`、`profiles.ts`、`catalog.ts`
- **AI 助手与独立悬浮窗**：`features/assistant/AssistantDrawer.tsx`、`AssistantView.tsx`、`FloatingAssistantApp.tsx`（`index.html?window=assistant`）
- **设备监测 HUD 悬浮窗**：`features/telemetry/FloatingTelemetryHud.tsx`（`index.html?window=hud`）
- **在线更新**：`features/updater/SoftwareUpdateView.tsx`

### 核心前端纯算法与通信库（`lib/` & `components/`）
- **纯数学与计算引擎（均配 Node 单元测试）**：
  - `lib/layoutGrid.ts`：范德格拉夫九等分（`2:3:4:6`）、十二等分、Josef Müller-Brockmann 瑞士基线对齐方程、Karl Gerstner 58 单位复合网格、W3C CLREQ 中文行长估算与 4 种软件导出器
  - `lib/designerCalc.ts`：`⌘K / Ctrl+K` 设计师即时计算器（印刷尺寸+3mm出血、HEX→CMYK/RGB/HSL、双色 WCAG 2.1 对比度、画幅比例、`px↔rem`、`grid` 速算）
- **跨端适配与 IPC 封装**：`lib/shortcuts.ts`（macOS `⌘` / Windows `Ctrl+` 快捷键统一适配）、`lib/tauri.ts`、`lib/system.ts`、`lib/autosave.ts`、`lib/fonts.ts`、`lib/toolkit.ts`、`lib/cleaner.ts`、`lib/launcher.ts`、`lib/assistant.ts`、`lib/updater.ts`、`lib/theme.ts`
- **全局交互组件**：`components/CommandPalette.tsx`（命令面板 + 即时计算 + 6 项快捷动作）、`Sidebar.tsx`、`TopBar.tsx`、`DropOverlay.tsx`、`SchemaForm.tsx`、`AppleSwitch.tsx` / `AppleSlider.tsx` / `SegmentedTabs.tsx`

---

## 5. 运行时数据目录与桥接状态索引

数据根目录由 `core_plugin::resolve_data_dir()` 解析（可通过环境变量 `CT_V2_DATA_DIR` 重定向用于测试隔离）：

| 文件 / 子目录 | 所属模块 | 作用 |
| --- | --- | --- |
| `state.json` | `core-plugin` | 插件启用状态与用户配置 |
| `runtimes.json` | `core-runtime` | 外部引擎自定义路径覆盖 |
| `launcher-profiles.json` | `core-launcher` | 时区/环境变量启动方案与 Hook 审批指纹 |
| `autosave-verifications.json` | `core-autosave` | L3 文档重开核验记录（绑定精确磁盘 `mtime`） |
| `autosave-idle-config.json` | `core-autosave` | 闲时自动保存总开关、安全模式与软件规则 |
| `autosave-idle-events.json` | `core-autosave` | 闲时自动保存持久化事件日志与累计统计 |
| `bridges/autosave-config.json` | `core-autosave` ↔ `.aip` | macOS Illustrator 原生守护间隔与开关配置 |
| `bridges/aip-autosave-heartbeat.json` | `.aip` → `core-autosave` | macOS Illustrator 原生守护心跳（用于闲时守护自动避让） |
| `bridges/idle-document-history.json` | `core-autosave` | 闲时保存 `L1 → 24s mtime → L2` 落盘证据账本 |
| `bridges/font-glyph-index.json` | `core-fonts` ↔ `.aip` | 字形索引快照（含未安装本地字库路径） |
| `fonts.json` | `core-fonts` | 本地字库目录、自定义分组与商用授权标签 |
| `activity.json` | `core-system` | 每日创作时长统计与护眼休息提醒配置 |
| `assistant-config.json` | `core-assistant` | BYOK 模型地址、模型名与密钥（前端仅读掩码） |
| `clipboard.json` / `file-shelf.json` / `colors.json` | `core-toolkit` | 剪贴板历史与片段、素材暂存架、取色板 |
| `updater.json` | `core-updater` | 更新渠道设置与已跳过版本 |

---

## 6. 文档与 AI 专家知识库索引（`v2/docs/`）

> `v2/docs/` 下深度 ≤ 3 的所有 `.md` 文件会自动随安装包打包，并由 `core-assistant` 实时切片检索。

- **项目总纲与架构**：
  - `v2/docs/PROJECT_MEMORY_INDEX.md`（本文件：项目记忆总索引）
  - `v2/docs/ARCHITECTURE.md`（架构设计总览）
  - `v2/docs/PLUGIN_SPEC.md`（插件清单与执行模型规范）
  - `v2/docs/ONLINE_UPDATER_GUIDE.md`（双源在线更新与发布清单指南）
  - `v2/docs/TOOLBOX_USER_GUIDE.md`（用户使用手册）
  - `v2/docs/ILLUSTRATOR_TEXT_RECOVERY_DESIGN.md`（Illustrator 原生 `.aip` 转曲还原设计）
  - `v2/docs/WINDOWS_HANDOFF.md`（Windows 实机回归、体验精修与公测交付清单）
- **权威《平面设计网格系统知识库》（`v2/docs/grid-systems/`）**：
  - `00-index-and-taxonomy.md`：五大网格原型与 Agent 决策矩阵（Timothy Samara / Kimberly Elam）
  - `01-classical-canons-and-margins.md`：Van de Graaf / Villard de Honnecourt / Jan Tschichold 九等分（`2:3:4:6`）与十二等分、Robert Bringhurst 页面比例音程
  - `02-swiss-modular-and-baseline-math.md`：Josef Müller-Brockmann 瑞士模块与基线网格精确推导方程
  - `03-compound-unigrid-and-breaking.md`：Karl Gerstner 58 单位复合网格、Massimo Vignelli Unigrid 与破格法则
  - `04-cjk-editorial-and-digital-specs.md`：W3C CLREQ 中文整字版心、天头/地脚/订口/切口、印前出血与 UI 8pt 规范

---

## 7. 标准校验、构建与发布命令速查（在 `v2/` 目录执行）

```bash
# Rust 全量格式化 + 严格双模式 Clippy + 离线全工作区单测
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --lib --bins -- -D warnings
cargo test --workspace --locked --offline

# 前端类型检查 + 生产分包构建 + 插件校验 + 全量 Node 单元测试
pnpm --dir apps/desktop typecheck
pnpm --dir apps/desktop build
node scripts/validate-plugins.mjs
node --test scripts/release-pack.test.mjs scripts/designer-calc.test.mjs scripts/layout-grid.test.mjs scripts/domain-features.test.mjs scripts/sdk-tools.test.mjs

# 桌面开发预览（独立数据目录）
CT_V2_DATA_DIR=/tmp/ct-v2-dev pnpm dev

# 构建安装包
pnpm --dir apps/desktop tauri build                 # macOS (.app / .dmg)
pnpm --dir apps/desktop tauri build --bundles nsis  # Windows (.exe NSIS 中文向导)

# 合并双平台更新清单与同步宝塔镜像
node scripts/release-pack.mjs --help
node scripts/sync-baota-release.mjs --help
```

---

## 8. 版本演进记忆与下一阶段候选方向

### 已完成里程碑（`origin/main`）
- **v2.0 基座**：11 Core Crates + Tauri 2 双端架构、Illustrator 原生 `.aip` 转曲还原与守护桥接、双源在线更新（GitHub + 宝塔）、效率百宝箱、储存清理、系统维护与 AI 助手。
- **v2.1 跨端强化**：独立 CPU/GPU 与 64 位显存 + 多硬盘多分区监测、原生 Rust 跨平台闲时自动保存与 `L1→L2` 24s 落盘核验、桌面快捷方式、macOS/Windows 全局热键、插件市场官方模板一键安装。
- **v2.2 设计师日常效率 + 权威网格体系**：`⌘K / Ctrl+K` 设计师即时计算器、未安装字体视区懒加载真字形预览与授权清单导出、权威《平面设计网格系统知识库》（接入 AI 检索）与交互式版面网格计算器（`.jsx`/`.svg`/CSS/坐标导出）。
- **Windows 公测前精修与 10× 提速**：根治 CMD 弹窗、修复 `SendInput` 闲时重复按键、快捷键全面去 Mac 化、原生防休眠 Win32 线程、Tauri 原生保存导出对话框、纯原生 Win32 FFI 硬件采样提速（目标 < 200 ms）。

### 后续优先演进方向（待按用户公测反馈排序启动）
1. **悬浮灵感贴图板（PureRef Lite）+ 参考图离线提取色板（直出 Adobe `.ase` / CMYK / CSS）**
2. **视觉找茬对比器（Visual Diff 卷帘/像素红框）+ 客户审稿防盗水印 & 提案联系表（Contact Sheet）**
3. **排印字阶计算器（Modular Type Scale + 中英混排配对）+ 离线 PDF 印前体检 + 印前/色彩专家知识库扩容**
4. **社媒多比例安全区一键裁切 + 项目目录脚手架 & 可撤销批量规范重命名**
5. **远端社区插件市场（HTTPS + SHA-256）+ Windows 开源代码签名（SignPath.io）**
