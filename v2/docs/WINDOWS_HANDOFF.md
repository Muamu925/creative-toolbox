# 创作工具箱 v2 · Windows 端开发、实机优化与发布移交文档

> **目标环境**：Windows 11 桌面/开发主机（9950X3D + RTX 5090）  
> **工作目录**：`<repo>/v2`（切勿修改 `v2/` 以外的旧版 Python v0.10 历史文件）  
> **当前基线**：macOS 端 122 项 Rust 默认测试 + 7 组 C++17 测试 + 5 项 Node 测试 + 前端分包构建已全部通过；Windows 端 CMD 弹窗已彻底根治、多硬盘分区监测与 Win32 `GetSystemTimes` 精准 CPU 采样、闲时自动保存持久化与落盘核验桥接、`Ctrl+K` 设计师即时计算器以及未安装本地字体真字形实时预览均已合入 `main`。

---

## 1. Windows 端产品边界与硬性约束（必读）

1. **明确排除切号工具**：
   - Windows 版**不包含** `CC Switch`、`Cockpit Tools` 等切号功能。
   - 已在以下位置按 `target_os = "windows"` / `platform === "windows"` 落地排除逻辑，后续迭代请保持一致：
     - `v2/crates/core-system/src/telemetry.rs`（`CREATIVE_SIGNATURES` 排除切号进程）
     - `v2/crates/core-launcher/src/discovery.rs`（`detect_linked_tools()` 返回空）
     - `v2/apps/desktop/src-tauri/src/commands.rs`（`is_excluded_external_tool()` 过滤并拒绝 `cc-switch`、`cockpit-tools`）
     - `v2/apps/desktop/src/features/timezone/TimezoneLauncherView.tsx`（隐藏「工具联动」行）
2. **不做状态栏常驻数值工具**：保持 `setup_minimal_tray` 极简图标托盘（打开主窗口 / 切换 AI 悬浮窗 / 切换设备 HUD / 退出），不加托盘后台轮询。
3. **跨平台打包配置已解耦**：
   - `v2/apps/desktop/src-tauri/tauri.conf.json` 仅打包跨平台资源（`docs/`、`plugins/`、`registry/`），**不依赖 macOS `.aip` 插件**，Windows 克隆后可直接 `tauri build`。
4. **许可证与离线构建**：遵循 **MIT** 许可；尽量复用 `v2/Cargo.lock` 已锁定依赖，不引入 GPL/AGPL 依赖。

---

## 2. Windows 开发环境准备与一键基线检查

必备工具：
- Rust (`rustup`, `x86_64-pc-windows-msvc` + Visual Studio C++ Build Tools)
- Node.js 22+ 与 pnpm 9/10 (`corepack enable`)
- WebView2 Runtime（Windows 11 默认自带）

克隆仓库并验证基线：

```powershell
git clone https://github.com/Muamu925/creative-toolbox.git
cd creative-toolbox/v2

# 安装前端依赖
pnpm install

# Rust 编译、严格零警告 Clippy 与全量单测
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked

# 前端 TypeScript 检查、分包构建与插件清单验证
pnpm --dir apps/desktop typecheck
pnpm --dir apps/desktop build
node scripts/validate-plugins.mjs

# 启动桌面开发模式（使用独立数据目录避免污染）
$env:CT_V2_DATA_DIR = "$env:TEMP\ct-v2-dev"
pnpm dev
```

---

## 3. Windows 端重点实机验收与优化清单

以下是已在 macOS 上完成结构与解析器单测、但**必须在真机 Windows 11 上实测与调优**的核心链路：

### P0｜核心系统调用实机验证与调优
1. **硬件监测与独立 CPU / GPU / 多硬盘分离采集**（`v2/crates/core-system/src/telemetry.rs`、`WorkbenchPage.tsx`）：
   - 已实现：单次隐藏 PowerShell（`CREATE_NO_WINDOW`，并彻底补齐后台 `tasklist` / CLI 插件 / Hook 子进程无黑窗标志，杜绝 CMD 弹窗）查询 + `[IO.DriveInfo]::GetDrives()` **全部固定盘与外置盘枚举**（同时展示总剩余空间与每块盘独立容量条，如 `系统 (C:)`、`软件 (D:)`）+ Win32 `GetSystemTimes` 差分精准 CPU 采样 + 注册表 64 位 `HardwareInformation.qwMemorySize`（规避 4 GB 截断）+ 网卡收发字节差分（实时 ↑/↓ 网速）+ 进程 `TotalProcessorTime` 差分（真实 Top 5 进程 CPU%），并通过 `std::thread::scope` 与 `nvidia-smi` **并行采集**独立显卡实时负载、已用/总显存与温度（无 NVIDIA 时自动回退 Windows GPU Engine 计数器）。
   - 已实现双显卡拓扑识别：在 `9950X3D 核显 + RTX 5090 独显` 环境下自动标记 `gpu_architecture = "hybrid"`、过滤虚拟显示器驱动（Microsoft Basic / Parsec / Oray 等），并将独立显卡锁定为 `primary_gpu`，在工作台与悬浮 HUD 中与 CPU / 系统内存独立展示。
   - 实机验收点：确认全程无 CMD 弹窗闪烁；确认工作台完整展示 C 盘/D 盘等多硬盘卡片、非 0 实时 CPU 占用、RTX 5090 完整 32 GB 显存、实时 GPU 负载与温度、网速与进程 CPU%。
2. **原生 Rust 闲时自动保存守护引擎与落盘核验桥接**（`v2/crates/core-autosave/src/idle_engine.rs`、`lib.rs`、`AutosaveGuardView.tsx`）：
   - 已实现：内置跨平台原生闲时自动保存守护（Windows 端零依赖调用 `user32` / `kernel32` FFI：`GetLastInputInfo`、`GetForegroundWindow`、`GetAsyncKeyState` 防抢笔检测与 `SendInput` 发送 `Ctrl+S`），事件记录持久化至 `autosave-idle-events.json`；命中已知磁盘路径的保存请求自动写入 `bridges/idle-document-history.json`（L1）并启动 24 秒 `mtime` 稳定核验升级至 L2，无缝接入严格重开核验列表。
   - 实机验收点：开启闲时守护（先「仅观察」→「仅提醒」→「自动保存」），验证重启后事件历史不丢失、停笔 3 秒触发一次且挂机不重复触发。
3. **桌面快捷方式一键创建与 NSIS 中文安装向导**（`v2/crates/core-system/src/shortcut.rs`、`tauri.conf.json`）：
   - 已实现：新增 `get_desktop_shortcut_status` / `create_desktop_shortcut` / `remove_desktop_shortcut` 三个 Tauri 命令，并在工作台顶部与「系统维护 → 桌面快捷方式」提供一键「添加到桌面 / 重新生成 / 移除」入口。
   - Windows 端使用 `[Environment]::GetFolderPath('Desktop')` 自动兼容 OneDrive 重定向桌面路径，通过环境变量传参给 `WScript.Shell` 生成 `创作工具箱 v2.lnk`（无命令注入、中文路径安全）。
   - `tauri.conf.json` 已补充 `bundle.windows.nsis`（`installMode: "currentUser"`, `languages: ["SimpChinese", "English"]`）。
   - 实机验收点：验证工作台「添加到桌面」一键生成 `.lnk`、双击正常拉起、点击「移除」正常清理，以及 OneDrive 桌面路径兼容性。
4. **Windows 高 DPI 屏幕吸管、一步截屏 OCR 与全局热键**（`core-toolkit/src/color.rs`、`ocr.rs`、`src-tauri/src/lib.rs`）：
   - 已升级：Windows 取色改为高 DPI 全屏像素吸管悬浮层（实时预览 HEX/RGB，左键采样、右键/Esc 取消，失败自动回退系统调色板）；Windows OCR 支持自动唤起 `ms-screenclip:` 并监听剪贴板序列号实现一步框选识别；后台通过 Win32 `RegisterHotKey` 注册全局热键 `Ctrl+Alt+J`（悬浮 AI 助手）与 `Ctrl+Alt+H`（设备监测 HUD）。
   - 实机验收点：在 150%/200% 缩放屏下实测屏幕吸管像素精准对齐、`ms-screenclip:` 一步框选中文 OCR、全屏软件下 `Ctrl+Alt+J/H` 呼出悬浮窗，以及扩展市场一键安装 `OxiPNG` / `FFmpeg GIF` 官方模板插件。
5. **安全储存清理与回收站往返**（`v2/crates/core-cleaner/src/lib.rs`）：
   - 实测 `WINDOWS_CLEANER_RULES`（Adobe Media Cache / App Caches / Figma / 剪映 / `AppData\Local\Temp` / npm & pnpm cache）扫描准确率。
   - 用临时测试文件验证 `Microsoft.VisualBasic.FileIO.FileSystem` 移入 Windows 回收站及「回收站还原」完整闭环，确保中文路径、空格路径与长路径正常且不闪烁终端黑窗。
3. **离线 WinRT OCR 与剪贴板截图识字**（`v2/crates/core-toolkit/src/ocr.rs`）：
   - 实测 `Windows.Media.Ocr.OcrEngine` 对中文 + 英文混排图片及 `Win+Shift+S` 剪贴板截图的识别效果与错误提示（检查未安装中文 OCR 语言包时的友好引导）。
   - 如需一步框选截屏，可在 Windows 端补充轻量化透明选区或调用 `ms-screenclip:` 后监听剪贴板位图更新。
4. **防休眠守护、端口治理与 Winget**（`v2/apps/desktop/src-tauri/src/commands.rs`、`v2/crates/core-toolkit/src/maintenance.rs`）：
   - 实测 `SetThreadExecutionState(0x80000003)` 开关切换、异常关闭主进程后子进程自动退出（`powercfg /requests` 核验释放）。
   - 实测中文系统 Windows 下 `netstat -ano -p TCP`（确认 `LISTENING` / 本地化输出兼容性）、`tasklist /FO CSV /NH` 编码（GBK/UTF-8 兼容）与 `winget upgrade` 表格解析。
   - 实测 `System.Windows.Forms.ColorDialog` 在高 DPI（150%/200%）下的显示与置顶体验。

### P1｜Windows 桌面视觉与窗口体验打磨
5. **标题栏与窗口装饰**（`v2/apps/desktop/src-tauri/tauri.conf.json`、`TopBar.tsx`）：
   - 当前 `tauri.conf.json` 使用 macOS `titleBarStyle: "Overlay"`；在 Windows 11 上请检查窗口拖动区、最小化/最大化/关闭按钮及 Mica/Acrylic 背景效果，必要时新增 `tauri.windows.conf.json` 覆盖窗口样式。
6. **独立悬浮窗（AI 悬浮窗 & 设备监测 HUD）**：
   - 验证 Windows 11 多显示器、高分屏缩放与全屏软件下的置顶、拖动与失焦行为（确保设备 HUD 不抢焦点）。
7. **确认切号工具已彻底不可见**：
   - 检查「外部工具」页、「环境启动」页与命令面板（`Ctrl+K`），确认不出现 `CC Switch`、`Cockpit Tools` 及「工具联动」选项。

### P2｜Windows 安装包打包与双平台在线更新联调
8. **构建 NSIS 安装包并合入双平台 `latest.json`**：
   ```powershell
   # 1. 构建 Windows x64 NSIS 安装包
   pnpm --dir apps/desktop tauri build --bundles nsis

   # 2. 下载当前 GitHub Release 的 latest.json（保留已有 darwin-aarch64 条目）
   #    并将 Windows NSIS 安装包合并进同一份双平台 latest.json：
   $nsisExe = Get-ChildItem -Path "target\release\bundle\nsis" -Filter "*-setup.exe" | Select-Object -First 1
   node scripts/release-pack.mjs `
     --platform windows-x86_64 `
     --set-version 2.0.0 `
     --artifact "$($nsisExe.FullName)" `
     --merge-manifest "path\to\macos-latest.json" `
     --out-dir "target\release\bundle\updater"
   ```
9. **在线更新端到端实测**：
   - 将 `Cargo.toml` / `tauri.conf.json` 临时改为 `1.9.9`，启动客户端指向本地或 `https://github.com/Muamu925/creative-toolbox/releases/latest/download/latest.json`（及备用源 `https://toolbox.nichuan.shop/updates/latest.json`），验证：
     - 自动识别 `windows-x86_64` 与 `nsis_exe`
     - SHA-256 流式下载校验
     - 点击「启动新版安装程序」后暂存目录保留（`work.keep()` / `ready.dir.keep()`）、脱离进程拉起安装器并退出旧版客户端。
   - 上传 `creative-toolbox-v2_2.0.0_windows-x86_64-setup.exe` 与合并后的 `latest.json` 更新 GitHub Release `v2.0.0` 及宝塔备用源。
