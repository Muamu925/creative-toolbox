# 创作工具箱 v2 · Windows 端开发、实机优化与发布移交文档

> **目标环境**：Windows 11 桌面/开发主机（9950X3D + RTX 5090）  
> **工作目录**：`<repo>/v2`（切勿修改 `v2/` 以外的旧版 Python v0.10 历史文件）  
> **当前基线**：macOS 端 106 项 Rust 默认测试 + 7 组 C++17 测试 + 前端分包构建已全部通过；Windows 端全栈框架、解析器单测与在线更新双平台协议已就位，本阶段由 Windows 端 Agent 完成**实机编译、真机功能验证、性能/交互细节打磨与 Windows 安装包发布**。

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
1. **硬件监测采集性能**（`v2/crates/core-system/src/telemetry.rs`）：
   - 现状：通过单次隐藏 PowerShell（`CREATE_NO_WINDOW`）查询 CIM/WMI（CPU、内存、交换区、系统盘、电池、Top 5 进程）。
   - 优化目标：实测 9950X3D 多核下 CIM 单次耗时；如耗时 > 600ms 或希望展示更丰富指标（如 GPU 名称/显存占用、实时网速），可优先改用原生 Win32 API（如 `GlobalMemoryStatusEx`、`GetDiskFreeSpaceExW`、`GetSystemPowerStatus`、`PDH` / `nvidia-smi` 按需采集）降低冷启动延迟。
2. **安全储存清理与回收站往返**（`v2/crates/core-cleaner/src/lib.rs`）：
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
