# 创作工具箱 v2 · 全阶段审阅、验证与优化交接文档

> **交接日期**：2026-12-07（已含审阅 Agent 安全加固基线、`vorssaint-utils` A 组 6 大效率工具箱移植、macOS + Windows 双平台后端与前端适配、Windows 排除切号策略、双平台 `core-updater` 在线更新系统及前端 `React.lazy` 分包瘦身）  
> **交接对象**：负责对 `v2/` 全栈（10 个 Rust 微内核 Crate、Tauri 2 多窗口桌面壳、React Liquid Glass × Watermelon 前端、Illustrator 2026 原生 `.aip` 插件）进行**深度代码审阅、安全审计、边界压力测试、性能优化与实机视觉打磨**的审阅 Agent  
> **工作目录**：`v2`

---

## 1. 绝对隔离红线与许可约束（接手前必读）

1. **目录严格隔离**：
   - **严禁修改、移动、删除或 `git add` `v2/` 以外的任何文件**（仓库根目录保留历史 `0.10.3`、`autosave-lite/`、`illustrator-autosave/` 等参考文件）。
   - `.runtime/illustrator-sdk-2026/` 为官方 Adobe Illustrator 2026 SDK，**严格只读**，严禁在其目录内写入构建产物或 `.pyc`（调用 Python 时始终带 `-B` 或 `sys.dont_write_bytecode = True`）。
   - 唯一允许写入工作区外的位置为经用户授权后的 `/Applications/Adobe Illustrator 2026/Plug-ins.localized/CTTextRecovery.aip`（部署前请先暂存至 `/tmp/CTTextRecovery.aip`，因 macOS TCC 会拦截提权 shell 直接读取 `~/Documents`）。
2. **MIT 许可证合规边界**：
   - 本项目遵循 **MIT** 许可。所有外部参考项目的许可边界已登记在 [UPSTREAM_REFERENCES.md](./UPSTREAM_REFERENCES.md)（对 `vorssaint-utils`、`Mole`、`Cherry Studio`、`Pearcleaner` 等非 MIT 项目仅吸收功能思路与交互模式，全部以原创 Rust / C++17 / TypeScript 实现）。
3. **产品形态红线（用户明确要求）**：
   - **不做状态栏工具**：[lib.rs](../apps/desktop/src-tauri/src/lib.rs) 中的 `setup_minimal_tray` 仅保留极简托盘图标（打开主窗口 / 切换 AI 悬浮窗 / 切换设备 HUD / 退出），**零状态栏实时数值、零后台轮询线程**。全部新增工具模块均收纳在桌面主工作台与设计辅助中。
   - **Windows 端排除切号工具**：Windows 平台明确不包含 `CC Switch`、`Cockpit Tools` 等切号功能（后端已在 `core-system`、`core-launcher` 与 `commands.rs` 全面按 `target_os = "windows"` 过滤排除，前端同步隐藏联动入口）。
4. **离线构建友好**：
   - `v2/Cargo.lock` 已锁定全部依赖，当前零新增外部 crate，`--offline` 可全量编译与测试通过。

---

## 2. 当前已完成架构与产物全貌（Phase 1 → Phase 5 + A 组工具箱移植）

### 2.1 Rust Workspace（10 个独立 Crate + Tauri 2 桌面壳，版本号统一对齐 `2.0.0`，默认离线回归 **106/106 tests PASS**，含 2 项本机环境 `#[ignore]` 实测共 **108 项**）
- **`v2/crates/core-plugin`**（14 tests PASS）：插件清单校验、原子状态持久化与损坏备份恢复。
- **`v2/crates/core-runtime`**（27 tests PASS）：受控外部 CLI 调度、超时/取消、`image` + `vtracer` 内置引擎，内置插件 `builtin:image-convert`（支持 `WebP / JPG / PNG` 批量转换、Lanczos3 最大宽度等比缩放与 JPEG 品质调节）。
- **`v2/crates/core-launcher`**（11 tests PASS）：跨应用 IANA 时区独立注入启动、Hook 指纹审批；Windows 平台排除 `CC Switch` / `Cockpit Tools` 切号探测。
- **`v2/crates/core-autosave`**（4 tests PASS）：三级证据核验（L0–L3）+ Illustrator 原生守护策略双向读写（`bridges/autosave-config.json` & `aip-autosave-heartbeat.json`）。
- **`v2/crates/core-fonts`**（5 tests PASS）：SFNT 解析、字体架分组/授权标注、macOS `CTFontManager` 与 Windows `AddFontResourceExW` 临时激活与 `font-glyph-index.json` 导出。
- **`v2/crates/core-system`**（7 tests PASS）：Apple Silicon 深度硬件采集 + Windows 原生单次隐藏 PowerShell CIM/WMI 采集（CPU、内存、交换区、系统盘、电池与高负载进程，Windows 端排除切号进程签名）+ 屏幕时间与休息提醒。
- **`v2/crates/core-assistant`**（3 tests PASS）：BYOK DeepSeek / OpenAI 兼容配置、本地 `docs/` 检索、实时 SSE 逐字流式解析（支持 `content` + `deepseek-reasoner` `reasoning_content` + 取消）。
- **`v2/crates/core-cleaner`**（5 tests PASS + 1 `#[ignore]` 原生废纸篓往返）：MIT 原生双平台安全储存清理（macOS 覆盖 `~/Library` 创意/系统/开发缓存并用 `NSFileManager` 移入废纸篓；Windows 覆盖 `AppData` Adobe/Figma/剪映/Temp/npm 缓存并用 `Microsoft.VisualBasic.FileIO` 安全移入回收站），整批预检、去重并拒绝符号链接逃逸。
- **`v2/crates/core-toolkit`**（6 tests PASS）：
  - [clipboard.rs](../crates/core-toolkit/src/clipboard.rs)：双平台系统剪贴板读写（macOS `pbpaste`/`pbcopy`、Windows `Get-Clipboard`/`Set-Clipboard`）、去重置顶持久化历史、追踪参数净化、印前规范文本片段 CRUD。
  - [shelf.rs](../crates/core-toolkit/src/shelf.rs)：素材暂存架状态持久化与实时磁盘元数据视图。
  - [color.rs](../crates/core-toolkit/src/color.rs)：macOS 系统取色面板 + Windows `System.Windows.Forms.ColorDialog` 原生调色板、精确 `HEX / RGB / HSL / 印刷 CMYK` 换算与色卡收藏。
  - [ocr.rs](../crates/core-toolkit/src/ocr.rs)：macOS 原生离线 Apple Vision OCR（屏幕录制权限预检、`0700` 临时目录、多栏按垂直留白分栏排序）+ QR/条码解析；Windows 原生离线 WinRT `Windows.Media.Ocr.OcrEngine` 图片与剪贴板截图识字。
  - [maintenance.rs](../crates/core-toolkit/src/maintenance.rs)：macOS `/Applications` + `~/Library` 残留审计（直接解析二进制/XML `Info.plist`）与 Windows `AppData` 残留审计；本机 TCP 监听端口（macOS `lsof` / Windows `netstat -ano` + `tasklist`）及终止前复核受保护进程；Homebrew（macOS）/ Winget（Windows）过期包只读检测。
- **`v2/crates/core-updater`**（11 tests PASS）：
  - 双平台原生在线更新引擎（复用 `reqwest + sha2 + flate2 + tar + zip`，零新增外部 Crate），自动识别 `darwin-aarch64` / `darwin-x86_64` / `windows-x86_64` / `windows-aarch64` 与包类型（`app_tar_gz` / `nsis_exe` / `msi` / `zip`）。
  - 支持 **GitHub Releases 优先 → 宝塔服务器（`https://toolbox.nichuan.shop/updates`）备用 → 自定义 HTTPS 清单** 多源自动回退、后端 `UpdateSession` 绑定校验、独立私密暂存目录、SHA-256 与声明长度复核、防路径穿越安全解包、macOS 同卷原子替换与启动失败回滚、Windows 安装程序脱离进程启动，以及 macOS 内置 Illustrator `.aip` 插件 SHA-256 同步检测。
- **`v2/apps/desktop/src-tauri`**（13 tests PASS + 1 `#[ignore]` 本地回环更新 E2E）：
  - [lib.rs](../apps/desktop/src-tauri/src/lib.rs)：极简图标托盘 `setup_minimal_tray`（零数值轮询），注册 86 项 Tauri IPC 命令。
  - [commands.rs](../apps/desktop/src-tauri/src/commands.rs)：双平台防休眠守护（macOS `caffeinate -d -i -w <pid>` / Windows `SetThreadExecutionState(0x80000003)` 父进程联动回收）、Windows 排除 `cc-switch`/`cockpit-tools` 外部工具、`install_aip_plugin` 严格宿主 Bundle ID + 私有暂存 + 验签 + 失败回滚。

### 2.2 桌面端前端（React + TypeScript + Tailwind + Motion · macOS 26/27 Liquid Glass）
- **六大主导航**：
  - `工作台`（`设备概览`（含 CPU ≥ 85% / 内存高压 / 磁盘 ≥ 90% 健康阈值提醒条）｜`储存清理`｜`系统维护`（[SystemMaintenanceView.tsx](../apps/desktop/src/features/maintenance/SystemMaintenanceView.tsx)））
  - `设计辅助`（`自动保存`｜`字体管理`｜`转曲还原`｜`效率百宝箱`（[UtilityToolkitView.tsx](../apps/desktop/src/features/toolkit/UtilityToolkitView.tsx)，支持从素材暂存架一键送入插件运行））
  - `AI 效率`（`环境启动`）、`插件运行`（现含 4 个内置插件，新增 `image-batch-convert`）、`外部工具`、`扩展与引擎`（`插件管理`｜`引擎管理`｜`软件更新`（[SoftwareUpdateView.tsx](../apps/desktop/src/features/updater/SoftwareUpdateView.tsx)，融合 Watermelon UI `Deployment Card`、`Labeled Progress Indicator`、`Integration Card`、`Layered Progressive Disclosure`、`Copy Confirm` 微交互；侧边栏底部版本胶囊直达，发现新版时顶栏浮现轻量提示胶囊））。
- **一键发版、双系统 CI 与宝塔托管**：提供 [release-pack.mjs](../scripts/release-pack.mjs)（支持 `--platform` / `--artifact` / `--merge-manifest` 合并双系统 `latest.json`）、[CI_RELEASE_WORKFLOW.example.yml](./CI_RELEASE_WORKFLOW.example.yml) 与 [ONLINE_UPDATER_GUIDE.md](./ONLINE_UPDATER_GUIDE.md)。
- **前端代码分割优化**：全量路由页、悬浮窗入口（[main.tsx](../apps/desktop/src/main.tsx)）及重量级子视图已改用 `React.lazy` + `<Suspense>`，配合 [vite.config.ts](../apps/desktop/vite.config.ts) 厂商分包，主业务包 `App-*.js` 从 `647.71 kB` 降至 **`88.51 kB`**（gzip `27.56 kB`），入口 `index-*.js` 仅 **`1.95 kB`**，构建 0 体积警告。
- **双形态全局 AI 助手**：应用内液态玻璃抽屉（[AssistantDrawer.tsx](../apps/desktop/src/features/assistant/AssistantDrawer.tsx)，`⌘J`）+ 独立置顶桌面悬浮窗（[FloatingAssistantApp.tsx](../apps/desktop/src/features/assistant/FloatingAssistantApp.tsx)）。
- **桌面悬浮设备监测条 HUD**：[FloatingTelemetryHud.tsx](../apps/desktop/src/features/telemetry/FloatingTelemetryHud.tsx)。
- **插件生态校验**：`node v2/scripts/validate-plugins.mjs` **9/9 PASS**（含新增 `v2/plugins/image-batch-convert/ct-plugin.json`）。

### 2.3 Adobe Illustrator 2026 原生插件（`CTTextRecovery.aip`，arm64）
- 源码根目录：[v2/native-extensions/illustrator-aip/](../native-extensions/illustrator-aip/)
- 核心纯 C++17 模块（6 组单测 + ASan/UBSan 全通过）+ macOS Vision/CoreText 宿主层 + 15 秒 `AITimerSuite` 热加载自动保存守护。
- **关键宿主踩坑记录（勿回退）**：Illustrator 30.1.0 SweetPea 加载器要求插件包必须包含 286 字节 Data-Fork Carbon 资源映射 `Contents/Resources/CTTextRecovery.rsrc`（由 `xcrun Rez -useDF` 生成）与 4 字节对齐 `plugin.pipl`；实机已在 Illustrator 2026 (`30.1.0`) 验证加载无报错。

### 2.4 已生成的 Release 产物与部署状态
- macOS 应用包：`v2/target/release/bundle/macos/创作工具箱 v2.app`（已随本次更新重新编译打包，含 `image-batch-convert`、`core-toolkit`、最新 `docs/` 及预构建 `CTTextRecovery.aip`）
- macOS 分发镜像：`v2/target/release/bundle/dmg/创作工具箱 v2_2.0.0_aarch64.dmg`
- 本机 Illustrator 插件已部署：`/Applications/Adobe Illustrator 2026/Plug-ins.localized/CTTextRecovery.aip`

---

## 3. 跨进程桥接协议与数据路径契约

所有桌面端 ↔ Illustrator 插件通信均通过本机原子文件完成（写 `.tmp` 后 `rename`）：

| 文件路径 | 写入方 | 读取方 | 用途与关键字段 |
| --- | --- | --- | --- |
| `~/Library/Application Support/CreativeToolboxV2/bridges/font-glyph-index.json` | 桌面端 `core-fonts` | `CTTextRecovery.aip` | 同步系统 + 未安装本地字体路径与 PostScript 名，用于 CoreText 字形比对 |
| `~/Library/Application Support/CreativeToolboxV2/bridges/aip-startup.json` | `CTTextRecovery.aip` | 桌面端 `commands.rs` | 插件启动回执（`version`, `startup_err`, `timestamp`） |
| `~/Library/Application Support/CreativeToolboxV2/bridges/last-illustrator-scan.json` | `CTTextRecovery.aip` | 桌面端 `IllustratorRecoveryView` | 最近一次转曲识别文本、置信度、推算字号、是否回写及 Top-5 候选字体 |
| `~/Library/Application Support/CreativeToolboxV2/bridges/autosave-config.json` | 双向（桌面端 / 插件） | 双向（15s `stat` 热重载） | `enabled`, `interval_minutes`, `only_saved_documents`, `updated_by`, `updated_at` |
| `~/Library/Application Support/CreativeToolboxV2/bridges/aip-autosave-heartbeat.json` | `CTTextRecovery.aip` | 桌面端 `core-autosave` | 插件心跳时间戳、上次保存路径/状态、累计静默保存次数 |
| `~/Library/Application Support/AutosaveLite/DocumentHistory/index.json` | `CTTextRecovery.aip` | 桌面端 `core-autosave` | 三级证据核验历史索引 |

---

## 4. 重点待审阅、验证与优化清单（供审阅 Agent 直接攻坚）

> 注：初版清单中的「`install_aip_plugin` 元字符拦截加固」、「`AppContext::Drop` + `caffeinate -w <pid>` 回收」及「移除状态栏后台 10 秒轮询线程」**已在本次交付中完成**。以下为当前剩余的高价值审阅与优化项：

### P0｜安全边界、跨卷兼容与原生插件鲁棒性
1. **`core-cleaner` 与 `core-toolkit::maintenance` 移入废纸篓跨卷/Put-Back 优化**（[core-cleaner/src/lib.rs](../crates/core-cleaner/src/lib.rs)、[core-toolkit/src/maintenance.rs](../crates/core-toolkit/src/maintenance.rs)）
   - 现状：使用 `fs::rename(src, home/.Trash/...)` 移入废纸篓，并已禁止 symlink 逃逸与 `~/Library` 根/一级目录误删。
   - 建议审阅与优化：当目标位于外置磁盘或不同 APFS 卷时，`fs::rename` 可能返回 `EXDEV`；建议在 macOS 上改为调用原生 `NSFileManager::trashItemAtURL`（`objc2-foundation` 已在依赖树中），既支持跨卷又能保留 macOS 原生「放回原处（Put Back）」元数据。
2. **`CTTextRecovery.aip` 自动保存重入保护与严格 JSON 解析**（[CTTextRecoveryPlugin.cpp](../native-extensions/illustrator-aip/HostMac/CTTextRecoveryPlugin.cpp)）
   - 为 `RunSafeAutosavePass` 增加 `fAutosaveInProgress` 重入标志，并在保存大文档完成后再刷新 `fLastAutosaveRunTs`。
   - 将 `upsert_autosave_history_entry` 的 `{...}` 扫描升级为忽略引号内转义字符的状态机解析（避免路径含 `}` 截断），补充 C++17 单测。
3. **`core-toolkit::ocr` JXA Vision 权限与大分辨率截图验证**（[core-toolkit/src/ocr.rs](../crates/core-toolkit/src/ocr.rs)）
   - 实机测试未授予 macOS「屏幕录制」权限时 `screencapture -i -x` 的返回行为，确保向用户给出清晰的「系统设置 → 隐私与安全性 → 屏幕录制」引导提示。
   - 测试 5K Retina 截图下 JXA Vision 耗时与排序精度（特别是中英混排多栏排版）。

### P1｜macOS 原生交互深化与实机视觉打磨
4. **独立悬浮窗在 macOS 全屏 Space 下的 `NSPanel` 行为深化**（[commands.rs](../apps/desktop/src-tauri/src/commands.rs)）
   - 实机验证在全屏 Illustrator 下点击 `assistant-float` / `telemetry-hud` 是否导致 Space 切回主桌面；若会，通过已锁定的 `objc2-app-kit` 补充 `NSWindowCollectionBehaviorFullScreenAuxiliary` 与 `NSFloatingWindowLevel`。
5. **Illustrator 转曲还原颜色继承与字号实机校准**（[CTTextRecoveryPlugin.cpp](../native-extensions/illustrator-aip/HostMac/CTTextRecoveryPlugin.cpp)）
   - 读取首个转曲路径的 `AIPathStyleSuite` 纯色填充（RGB/CMYK/Gray）并回写到新建 `AITextFrame`。
   - 实机用思源黑体、苹方、英文衬线/无衬线与多行段落校准 `baseline_y` 与 `estimated_font_size_pt`。
6. **桌面端浅色 / 深色 Liquid Glass 实机视觉审阅**：
   - 核查最小窗口尺寸 `940×640` 下 `TopBar`、`UtilityToolkitView`（4 个分段标签）、`SystemMaintenanceView`（展开应用残留列表）的布局呼吸感、滚动与深色模式对比度。
   - 检查 `FileShelf` 与全局文件拖放（`onDragDropEvent`）联动：当用户正处于 `设计辅助 → 效率百宝箱 → 素材暂存架` 时拖入文件，可考虑直接收入暂存架。

### P2｜目标环境实机验收项
7. **Windows 11 实机与 CI 构建验收**：在 `windows-latest` Runner 或本地 Windows 11 实测 `cargo test --workspace`、NSIS `.exe` 打包、回收站清理、WinRT 离线 OCR、`SetThreadExecutionState` 防休眠，以及确认外部工具与环境启动中不出现切号工具。
8. **在线更新公网链路实机联调**：待配置 `toolbox.nichuan.shop` DNS A 记录与宝塔 HTTPS 后，用 `node v2/scripts/release-pack.mjs --upload-baota` 实测「断网 GitHub → 回退宝塔服务器 → 下载校验 → 原子替换热重启 / Windows 安装程序启动」完整链路。

---

## 5. 审阅 Agent 一键复现与回归验收命令

```bash
# 1. C++17 核心单测 + ASan/UBSan + Illustrator 2026 .aip 原生构建
python3 -B v2/native-extensions/illustrator-aip/scripts/build_and_test.py --sanitize --build-aip

# 2. 验证 .aip 签名
codesign --verify --deep --strict -vvv v2/native-extensions/illustrator-aip/build/products/CTTextRecovery.aip

# 3. Rust 全工作区格式、严格零警告 Clippy 与 86 项全量单测（离线）
cargo fmt --manifest-path v2/Cargo.toml --all -- --check
cargo clippy --manifest-path v2/Cargo.toml --workspace --all-targets --offline -- -D warnings
cargo test --manifest-path v2/Cargo.toml --workspace --offline

# 4. 前端 TypeScript 严格校验、Vite 生产构建与插件生态清单校验（9/9）
pnpm --dir v2/apps/desktop typecheck
pnpm --dir v2/apps/desktop build
node v2/scripts/validate-plugins.mjs

# 5. 正式 macOS Release 应用包与 DMG 构建（.app 沙盒内可完成，hdiutil 需本机 IOKit）
pnpm --dir v2/apps/desktop tauri build --bundles app -- --offline
hdiutil create -volname "创作工具箱 v2" \
  -srcfolder "v2/target/release/bundle/macos/创作工具箱 v2.app" \
  -ov -format UDZO \
  "v2/target/release/bundle/dmg/创作工具箱 v2_2.0.0_aarch64.dmg"
```
