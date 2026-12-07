# 创作工具箱 v2 · 后端架构审阅与决策交接文档

> **交接日期**：2026-12-06  
> **交接对象**：负责对 `v2/` 整体后端架构进行**深度审阅、压力与边界测试、安全/并发/跨平台优化**的后续 Agent  
> **工作目录**：`v2`（严格隔离，绝不动 `v2/` 以外任何文件）

---

## 1. 交接背景与审阅目标

### 1.1 背景
原项目（`v0.10.3`）采用 **Python + PySide6** 单体架构，同时承担后台空闲自动保存（强依赖 macOS 辅助功能/输入监控权限与签名）和前端素材库/字体/配色/项目工作台，导致架构沉重、双重心互相拖累、缺乏社区可扩展能力。

现已决策重构为 **Creative Toolbox v2**：面向广大设计师与 AI 时代创作者的**跨平台（macOS + Windows）开源插件工作台**，采用 **Tauri 2（Rust 微内核 + React/TS）+ 独立原生扩展**架构。目前 **Phase 0（工具链）与 Phase 1（微内核主壳 + 插件底座 + 图吧外置神器探测 + 内置示范引擎）** 已完成初版落地。

### 1.2 绝对隔离红线（接手前必读）
- **严禁修改、移动、删除或 `git add` `v2/` 以外的任何文件**。
- 原工作区根目录存在 61 项已修改跟踪文件与 21 个未跟踪入口（含本地 `0.10.3`、已验收的 `autosave-lite/` 0.1.4、`illustrator-autosave/`、`docs/handoff/`，以及个人配置/临时文件如 `Rn7IUL2mlVaM-fixed.yaml`），切勿触碰或执行仓库根级 `git add -A`。

### 1.3 期望审阅 Agent 产出的成果
1. **后端架构审查报告**：逐项核查并发模型、锁安全性、跨平台文件与进程语义（尤其 Windows 差异）、安全边界与错误处理。
2. **高优先级缺陷修复与优化**：直接修复确认的跨平台 bug、安全缺口与性能瓶颈，并保持 `core-plugin` / `core-runtime` / `src-tauri` 模块边界清晰。
3. **测试体系补强**：补充边界用例、损坏恢复测试、安全注入/越界测试、并发/超时测试与外部 CLI 集成测试。
4. **Phase 2 接口预审**：在不动摇已定 ADR 的前提下，为 Phase 2（`core-launcher` 全应用时区与环境启动器）与未来 MCP 暴露层敲定稳健的 Trait/Crate 抽象。

---

## 2. 核心架构决策记录（ADRs）

以下决策已经与项目负责人充分对齐确认。**审阅时请在这些大方向内做深度优化，不要推翻已定技术栈或产品边界。**

### ADR-01：核心技术栈选型 — Tauri 2（Rust 微内核 + React/TS）+ 独立原生扩展
- **为什么放弃 PySide6**：打包体积大（80–150MB）、QSS 表达力与动态插件扩展弱、多端维护成本高。
- **为什么选 Tauri 2 + Rust（而非 Electron 或 Flutter）**：
  - 安装包轻量（~15MB）、常驻内存低（设计师同时运行 Adobe / TouchDesigner / Chrome 内存紧张）；
  - 与参考项目 `farion1231/cc-switch` 同源技术栈，且 Rust Core 与 `iUshio/codexTimeZoneRev` 的 `native/launcher_core` 工程理念一致；
  - Web 前端具备最强动态插件 UI 扩展力，且**前端组件可直接复用到未来 Phase 4 Illustrator 原生 `.aip` 内嵌的 WebKit / WebView2 面板中**。
- **依赖约束**：`reqwest` 显式启用 `rustls-tls` 避免 OpenSSL 跨平台链接问题；`vtracer` 与 `image` 作为纯 Rust 内置零依赖示范引擎。

### ADR-02：三圈产品模型与「Yunzai + ZeroBot」混合共创生态
- **内圈 · 稀缺王牌自研（核心招牌）**：
  1. 防崩自动保存守护（独立原生进程）
  2. 全应用通用时区与环境启动器（联动 `cc-switch` / `cockpit-tools`）
  3. 本地字体架（分组 + 未安装字体临时激活 + 字形指纹索引）
  4. 自研 Illustrator 原生 `.aip` 插件（转曲文字还原 + 联动未安装字体临时激活 + 文本合并 + 宿主内保存）
- **中圈 · 声明式插件二次封装（`ct-plugin.json` v1）**：
  - 吸收 **Yunzai-Bot**：目录即插件热插拔、锅巴式 JSON Schema 自动生成可视化配置表单、社区索引库 PR 上架（`registry/plugins-index.json`）；
  - 吸收 **ZeroBot-Plugin**：显式权限声明、独立物理禁用（禁用即零资源占用）、统一能力上下文、禁止 Shell 字符串拼接；
  - 面向 AI 时代预留：所有插件动作与配置均为标准 JSON Schema，后续可无缝挂载本地 MCP Server 供 Codex / Claude / Antigravity 调用。
- **外圈 · 图吧式官方 Release 托管（`registry/external-tools.json`）**：
  - 对本身极深度的独立开源软件（如 `codexTimeZoneRev`、`cc-switch`、`cockpit-tools`、`zixing`、`BeeRef`、`LosslessCut`、`Upscayl`），**坚决不重写源码**，只做精选清单、本机安装探测、自定义路径绑定、官方 Releases 直达与安全拉起。

### ADR-03：防崩自动保存守护必须与主桌面壳拆进程解耦
- macOS 的辅助功能（Accessibility）与输入监控（Input Monitoring）权限与进程签名强绑定。
- 因此主工具箱**绝不申请高危输入监控权限**；macOS 直接延续已有且已通过 Illustrator 30.1.0 真机重开验收的 Swift `autosave-lite`（0.1.4），Windows 按 `autosave-lite/WINDOWS_HANDOFF.md` 另建轻量原生托盘；主壳仅通过只读本地状态目录与守护端联动。

### ADR-04：开源许可合规与外部工具集成原则
- 借鉴 `sucvvi/zixing`、`iUshio/codexTimeZoneRev`、`farion1231/cc-switch`、`jlcodes99/cockpit-tools` 的架构思路时，核心代码必须独立编写、核对上游协议并注明致谢。
- 外部高传染协议（GPL/AGPL）或大体积二进制引擎（如 `ffmpeg`、`gallery-dl`、`oxipng`）不直接打包进 MIT 主仓库，而是走本机探测或按需从官方源下载并做 SHA-256 校验。

### ADR-05：必须延续的历史项目记忆底线（源自 `docs/handoff/项目记忆.md`）
- 自动保存领域严格区分三级证据：**保存请求已发出 ≠ 磁盘观察到变化 ≠ 关闭重开后内容保留**。
- **不再恢复已明确砍掉的方向**：Illustrator 语言切换入口、崩溃抢救入口。
- 状态与数据持久化必须保证**原子性**与**绝不破坏原用户资料**；所有开发与测试默认支持环境变量隔离目录（`CT_V2_DATA_DIR`）。

---

## 3. 当前后端代码地图与数据流

### 3.1 Workspace 成员
- 根配置：`v2/Cargo.toml`（`resolver = "2"`, `edition = "2021"`, `version = "2.0.0-alpha.1"`）
- 三个成员：
  1. `v2/crates/core-plugin`（零 GUI / 零网络依赖的纯插件内核）
  2. `v2/crates/core-runtime`（图吧探测、按需下载校验、命令与内置引擎执行器）
  3. `v2/apps/desktop/src-tauri`（Tauri 2 IPC 桥接与状态宿主）

### 3.2 模块职责清单

| 文件 | 职责与核心类型 |
| --- | --- |
| `crates/core-plugin/src/manifest.rs` | `PluginManifest`、`PluginKind`（4 类）、`Permission`（9 项）、`ConfigField`（6 种表单控件）、`PluginActionSpec`；`validate_manifest()` 校验协议版本、ID 合法性（防路径穿越）、字段 key 唯一性、数值范围与 CLI 动作必填项。 |
| `crates/core-plugin/src/state.rs` | `resolve_data_dir()`（优先 `CT_V2_DATA_DIR`，默认系统应用数据目录 `CreativeToolboxV2`）；`PluginsState` 持久化至 `plugins-state.json`；`effective_config()` 合并默认值与用户保存配置。 |
| `crates/core-plugin/src/registry.rs` | `PluginRegistry::scan()` 双目录扫描（`v2/plugins` 内置 + `<data_dir>/plugins` 用户目录，同 ID 用户覆盖内置，异常清单记入 `load_errors` 不崩盘）；`import_local_plugin()` 校验后无符号链接复制到用户目录；`match_files()` 按后缀匹配已启用插件。 |
| `crates/core-runtime/src/catalog.rs` | `ExternalToolCatalog`（读 `registry/external-tools.json`）、`MarketplaceIndex`（读 `registry/plugins-index.json`）、`RuntimeSpec`、`RuntimesState`（持久化 `runtimes-state.json`）与 `default_runtime_specs()`。 |
| `crates/core-runtime/src/detector.rs` | 跨平台探测本机外部工具与 CLI 引擎（优先自定义路径 → 托管目录 → macOS `/Applications` / `~/Applications` / `Info.plist` / `PATH` 或 Windows 已知路径 / `PATH`）；`launch_external_tool()` 安全拉起（macOS `.app` 走 `open -a`，绝不经 `sh -c`）。 |
| `crates/core-runtime/src/downloader.rs` | `compute_sha256()`、`verify_sha256()`、`extract_archive_safely()`（支持 `.zip` / `.tar.gz`，拦截 Zip Slip `..` 与绝对路径）、`install_runtime_from_url()`。 |
| `crates/core-runtime/src/runner.rs` | `resolve_args()` 逐参数插值（零 Shell 拼接）；`run_cli_plugin()` 支持 `builtin:vtracer`（PNG/JPG/WebP → SVG + 预览）、`builtin:image-inspect`（尺寸/色彩/SHA-256 报告）以及外部 CLI 子进程执行。 |
| `apps/desktop/src-tauri/src/lib.rs` | Tauri 2 Builder 初始化、`tauri-plugin-dialog` / `tauri-plugin-opener` 挂载、`AppContext` 状态注册。 |
| `apps/desktop/src-tauri/src/commands.rs` | 暴露 14 个 IPC 命令：`list_plugins`, `rescan_plugins`, `set_plugin_enabled`, `save_plugin_config`, `import_local_plugin`, `run_plugin_action`, `list_external_tools`, `launch_external_tool`, `set_external_tool_path`, `list_runtimes`, `set_runtime_path`, `get_marketplace_index`, `get_app_paths`, `open_path_in_os`。 |

---

## 4. 重点审阅、测试与优化清单（7 大高价值改进点）

以下是我们在 Phase 1 落地时明确识别、特意留待后端审阅 Agent 逐项审计与加固的关键点：

### ① 异步并发与任务调度（高优先级）
- **现状**：`commands.rs` 中全部 14 个 Tauri command 均为同步函数；`run_plugin_action` 在同一线程串行处理 `input_files`，批量处理大图（如 50 张 PNG 走 `vtracer` 或慢速外部 CLI）会阻塞调用线程，且无**超时、取消（Cancel）与流式进度事件**。
- **审阅优化建议**：
  - 将重 I/O 与计算型命令迁为 `async fn` + `tokio::task::spawn_blocking`（或独立任务队列管理器 `TaskManager`）；
  - 外部 CLI 执行增加可配置超时与子进程终止（kill on cancel/timeout）；
  - 通过 Tauri Event（如 `plugin-task-progress`）推送逐文件进度与增量日志，避免大批量任务“假死”。

### ② 跨平台原子写入与状态损坏降级（高优先级 — 含 Windows 实坑）
- **现状（已确认跨平台隐患）**：`core-plugin/src/state.rs` 与 `core-runtime/src/catalog.rs` 的 `save_atomic` 使用 `fs::write(tmp) -> fs::rename(tmp, target)`。**在 POSIX（macOS/Linux）上 `rename` 会原子覆盖已有目标，但在 Windows 上当 `target` 已存在时 `std::fs::rename` 会返回 `AlreadyExists` / 失败！**
- **现状（损坏恢复缺口）**：`AppContext::initialize()` 目前对 `PluginsState::load` 和 `RuntimesState::load` 使用 `.unwrap_or_default()`，状态文件损坏时会静默回退为空，下次保存会覆盖损坏原件。
- **审阅优化建议**：
  - 抽离公共跨平台原子落盘工具（例如使用 `tempfile::NamedTempFile::persist` 或在 `#[cfg(windows)]` 使用 `ReplaceFileW` / 安全替换策略），并写跨平台语义单测；
  - 损坏 JSON 时自动备份为 `*.corrupt.<timestamp>.json` 并向前端返回可见告警（参考项目原有 `DESIGN.md` 原则）；
  - 审阅 `AppContext` 内三把 `Mutex`（`plugins_state`, `runtimes_state`, `registry`）的加锁顺序与粒度，防止未来并发调用出现死锁或竞态。

### ③ 权限声明的运行时强制执行与安全边界（高优先级）
- **现状**：`ct-plugin.json` 已要求声明 `permissions`，但 `runner.rs` **尚未在执行期强制校验权限**（例如未声明 `fs.write` 仍可写出文件，未声明 `process.spawn` 仍可拉起外部进程）。
- **其他安全审阅点**：
  - `output_dir` 与 `output_suffix` 需防路径穿越（例如恶意插件把 `output_suffix` 写成 `/../../../evil` 或把 `output_dir` 指向敏感目录）；
  - 外部 CLI 的 `resolve_args` 虽杜绝了 Shell 注入，但当 `{{config.xxx}}` 填入以 `-` 开头的字符串时可能触发命令行参数注入（Argument Injection），建议在协议层支持校验规则或参数边界；
  - `import_local_plugin` 已拦截符号链接，建议补充**单插件最大文件数与总字节数上限**（防目录/Zip 炸弹），并处理跨卷（Cross-device link `EXDEV`）导入场景；
  - `open_path_in_os` 目前接受前端传入任意 `path`，建议审阅是否需要路径范围校验（或限制为打开已登记目录/输出文件所在目录）。

### ④ 跨平台探测精度与下载器闭环（中高优先级）
- **现状（macOS 实坑）**：`detector.rs` 的 `detect_macos_app` 通过 `fs::read_to_string(Info.plist)` 查找 `bundle_ids`，但 macOS 上大量 `.app` 的 `Info.plist` 为**二进制格式（`bplist00`）**，按 UTF-8 文本读取会直接失败！
- **现状（性能与功能）**：`list_external_tools` 每次调用都重新读 JSON 并全量扫目录；`downloader.rs` 的 `extract_archive_safely` 在 `tar.gz` 分支仅处理 `is_dir`/`is_file`，建议显式拒绝 `symlink`/`hardlink` 条目防逃逸；`install_runtime_from_url` 需补充 HTTP 超时、最大下载字节限制与 Tauri IPC 命令暴露。
- **审阅优化建议**：
  - 引入 `plist` crate（Cargo 依赖树中已存在）精确解析 XML 与 binary `Info.plist` 中的 `CFBundleIdentifier`；
  - 为探测结果增加可刷新的内存缓存，并补充真实 `tar.gz` 恶意符号链接单测。

### ⑤ Dev 与 Release 打包资源路径统一（中优先级）
- **现状**：`commands.rs` 的 `resolve_v2_root()` 目前依赖 `CARGO_MANIFEST_DIR` 和 `current_exe` 祖先目录定位 `plugins/` 和 `registry/`，在开发模式有效，但打包成 macOS `.app`（`Contents/Resources`）或 Windows MSI 安装包后会找不到内置资源。
- **审阅优化建议**：在 `tauri.conf.json` 配置 `bundle.resources` 打包 `../../plugins` 与 `../../registry`，并在 `AppContext::initialize(app_handle)` 中优先使用 `app.path().resource_dir()`，开发态回退到 `resolve_v2_root()`。

### ⑥ 结构化 IPC 错误模型（中优先级）
- **现状**：`commands.rs` 统一返回 `Result<T, String>`，前端无法区分“插件已禁用 / 引擎缺失 / 权限不足 / 文件不存在 / 状态锁异常”。
- **审阅优化建议**：定义统一的 `#[derive(Serialize)] struct ApiError { code: ErrorCode, message: String, detail: Option<String> }`，同时为未来 MCP Server 复用错误码做好铺垫。

### ⑦ 面向 Phase 2–5 的可扩展边界预审（中优先级）
请审阅当前 `crates/` 划分是否足以优雅承接下一阶段模块：
- **Phase 2 · `crates/core-launcher`**：跨平台全应用时区/环境变量/代理启动器（借鉴 `codexTimeZoneRev`，macOS `TZ` 注入 + Windows MSIX 包身份与安全启动预检 + 绑定 `cc-switch`/`cockpit-tools` 实例目录与启动前 Hook）。建议在本次审阅中明确 `LauncherProfile` 数据结构与 Hook 安全确认机制。
- **Phase 3 · `autosave-daemon` 只读契约 + `crates/core-fonts`**：定义主壳读取 `~/Library/Application Support/AutosaveLite/DocumentHistory/index.json` 的只读适配接口，以及跨平台字体临时激活/字形指纹 Trait。
- **MCP 暴露预留**：评估如何基于 `PluginManifest::config_schema` 自动派生 JSON Schema，供后续独立 MCP Server 桥接调用。

---

## 5. 五阶段路线与当前边界

| 阶段 | 状态 | 核心范围 |
| --- | --- | --- |
| Phase 0 | ✅ 已完成 | Rust / pnpm 工具链安装与 `v2/` 隔离骨架 |
| Phase 1 | ✅ 初版完成（**本轮审阅重点**） | Tauri 2 主壳、`ct-plugin.json` v1、热扫描/导入、锅巴式表单、图吧外置库、`builtin:vtracer` / `builtin:image-inspect` |
| Phase 2 | ⏳ 下一步 | 全应用通用时区与环境启动器（`core-launcher`）+ 切号工具联动 |
| Phase 3 | ⏳ 规划中 | 接入独立防崩守护 + 本地字体架（分组与临时激活） |
| Phase 4 | ⏳ 规划中 | 自研 Illustrator 原生 `.aip` 插件（转曲还原联动未安装字体激活 + 文本合并 + 宿主保存） |
| Phase 5 | ⏳ 规划中 | 素材采集归档插件 + `create-ct-plugin` 脚手架 + 社区索引发布 |

---

## 6. 当前验收基线与复现命令

本轮实测环境（2026-12-06，Apple Silicon macOS）：
- `rustc 1.99.0 (b940084d7 2026-09-28) (Homebrew)` / `cargo 1.99.0`
- `node v22.23.3` / `pnpm 12.11.2`
- 核心锁定版本：`tauri 2.13.0`、`tauri-plugin-dialog 2.9.0`、`tauri-plugin-opener 2.7.3`、`vtracer 0.6.5`、`image 0.25.10`、`reqwest 0.12.28`、`tokio 1.54.1`、`zip 2.6.1`、`tar 0.4.46`

### 6.1 已通过的验收基线

| 检查项 | 命令 | 实测结果 |
| --- | --- | --- |
| Rust 单元测试（`core-plugin`） | `cargo test --manifest-path v2/Cargo.toml --workspace --offline` | **7 passed / 0 failed**（清单合法与非法校验、路径穿越 ID 拦截、原子状态持久化、双目录扫描覆盖与错误降级、本地目录安全导入、后缀匹配） |
| Rust 单元测试（`core-runtime`） | 同上 | **7 passed / 0 failed**（SHA-256 校验通过/失败、Zip Slip 拦截、合法 zip 解压、非 shell 含空格/中文路径参数插值、自定义路径覆盖探测、`builtin:vtracer` 真实 PNG→SVG 转换、`builtin:image-inspect` 实测） |
| 前端 TypeScript 检查 | `pnpm --dir v2/apps/desktop typecheck` | **通过（0 errors）** |
| 前端 Vite 生产构建 | `pnpm --dir v2/apps/desktop build` | **通过（~0.9s，生成 `v2/apps/desktop/dist`）** |
| Tauri 2 原生二进制构建 | `pnpm --dir v2/apps/desktop tauri build --debug --no-bundle` | **通过（15.26s，零警告）**，产物：`v2/target/debug/creative-toolbox-desktop` |
| 仓库隔离校验 | `git status -sb` | 仅新增 `v2/` 目录，原有 `0.10.3` / `autosave-lite/` / `illustrator-autosave/` 与根目录文件零改动 |

### 6.2 审阅 Agent 复现命令（离线可跑）

```bash
# 1. Rust 全量单元测试（离线使用已拉取的 Cargo 缓存）
cargo test --manifest-path v2/Cargo.toml --workspace --offline

# 2. 前端类型检查与生产构建
pnpm --dir v2/apps/desktop typecheck
pnpm --dir v2/apps/desktop build

# 3. Tauri 2 原生调试构建（不打安装包）
pnpm --dir v2/apps/desktop tauri build --debug --no-bundle

# 4. 隔离数据目录启动桌面端（供人工或 UI 联调）
CT_V2_DATA_DIR=/tmp/ct-v2-review pnpm --dir v2 dev
```

### 6.3 本轮实测踩坑备忘
- **`vtracer 0.6.5` 预设枚举**：黑白预设变体名为 `vtracer::Preset::Bw`（而非 `Binary`），已在 `crates/core-runtime/src/runner.rs` 修正并测通。
- **`pnpm v12` 配置策略**：`v2/pnpm-workspace.yaml` 已显式配置 `allowBuilds`（放行 `esbuild` 与 `@tailwindcss/oxide`）与 `verifyDepsBeforeRun: false`，确保离线/沙盒环境下脚本执行顺畅。

---

## 7. 给接手审阅 Agent 的工作建议

1. **先跑基线再动手**：先执行第 6 节全部命令确认当前基线全绿，再开始审阅与重构。
2. **严守隔离与小步验证**：所有改动仅限 `v2/` 内；每修完一类问题（如 Windows 原子写、权限强制校验、二进制 plist 解析、异步执行队列）立即补齐对应单元测试并运行 `cargo test --workspace` 与 `pnpm --dir v2/apps/desktop typecheck`。
3. **务实优先、拒绝过度设计**：优先解决**真实跨平台正确性（Windows/macOS）、安全边界与异步稳定性**，不要引入重型框架或破坏现有简洁的 `ct-plugin.json` v1 协议兼容性。
4. **交付要求**：完成后更新本交接文档或补充一份《后端审阅与优化报告》，明确列出「已修复项、新增测试用例、实测结果、以及建议进入 Phase 2 前残留的风险项」。
