# 创作工具箱 v2 · Windows 端全面实机测试、体验打磨与公测前优化移交文档

> **同步基线**：`origin/main` @ `a7b2f2f`（GitHub Actions `macos-latest` + `windows-latest` 连续三连全绿：`#47871763166` / `#47874398743` / `#47965703642`）  
> **工作目录**：`<repo>/v2`（严禁修改 `v2/` 以外的旧版 Python v0.10 历史文件）  
> **本轮目标**：在面向外部真实用户发放 Windows 公测安装包前，由 Windows 端 Agent 完成 **全功能真机回归 → Windows 原生体验精修 → 边界与异常加固 → 打包实测与公测交付报告**。

---

## 0. 快速同步与基线确认

```powershell
git fetch origin
git checkout main
git pull --ff-only origin main
cd v2

# 1. 安装/同步前端依赖
pnpm install

# 2. 编译与零警告检查（与 CI 完全一致）
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --lib --bins -- -D warnings
cargo test --workspace --locked

# 3. 前端类型检查、构建、插件清单与全部 Node 单元测试
pnpm --dir apps/desktop typecheck
pnpm --dir apps/desktop build
node scripts/validate-plugins.mjs
node --test scripts/release-pack.test.mjs scripts/designer-calc.test.mjs scripts/layout-grid.test.mjs

# 4. 使用独立数据目录启动开发版进行真机调试
$env:CT_V2_DATA_DIR = "$env:TEMP\ct-v2-win-qa"
pnpm dev
```

---

## 1. Windows 端硬性产品边界与工程红线（必守）

1. **严禁出现切号工具**：Windows 端不包含 `CC Switch`、`Cockpit Tools` 及「环境启动 → 工具联动」区域（保持 `telemetry.rs`、`discovery.rs`、`commands.rs`、`TimezoneLauncherView.tsx` 中的过滤逻辑完整）。
2. **极简托盘定位**：保留 `setup_minimal_tray`（打开主窗口 / 切换 AI 悬浮窗 / 切换设备监测 HUD / 退出），不做状态栏常驻轮询数值工具。
3. **零黑窗弹窗（Zero Console Flash）**：所有后台或交互触发的 `std::process::Command` / `tokio::process::Command` 在 Windows 端必须设置 `.creation_flags(0x0800_0000)`（`CREATE_NO_WINDOW`）。
4. **许可证与离线构建**：遵循 MIT 许可；尽量不引入新 Rust 依赖以保持 `Cargo.lock` 离线兼容；严禁将个人服务器 IP 或本机绝对路径写入仓库。
5. **分支与提交规范**：建议在独立分支（如 `codex/v2-windows-beta-polish`）上开发并跑通全部校验，提交清晰的 QA 报告与修复 PR / 推送记录。

---

## 2. 本轮新增与亟需真机重点验收清单（基于 `022a546` → `a7b2f2f`）

以下 8 大模块均已合入 `main` 并通过 CI 编译和单测，**必须全部在真机 Windows 11 上实测，并将每项结果记录进 QA 报告**：

### P0-1｜彻底验证「零 CMD 弹窗」与高频后台轮询静默性
- **涉及代码**：`v2/crates/core-system/src/telemetry.rs`（`run_stdout`）、`v2/crates/core-runtime/src/process.rs`、`v2/crates/core-launcher/src/runner.rs`、`core-toolkit/`、`core-cleaner/`、`core-system/src/shortcut.rs`。
- **实测方法**：
  1. 同时开启「工作台主界面 + 桌面设备监测 HUD（每 3s 刷新）+ 防休眠守护」，连续观察 **3–5 分钟**。
  2. 依次点击：工作台手动刷新、桌面快捷方式创建/移除、安全储存清理（移入回收站）、屏幕取色器、截屏 OCR、监听端口刷新、运行内置/外部 CLI 插件（如 `OxiPNG` / `FFmpeg`）。
- **验收标准**：全程 **0 次 CMD / PowerShell 黑框闪烁**，任务栏无一闪而过的终端图标，不抢占前台焦点。

### P0-2｜硬件监测：多硬盘分区 + Win32 `GetSystemTimes` 精准 CPU + 双显卡拓扑
- **涉及代码**：`v2/crates/core-system/src/telemetry.rs`、`v2/apps/desktop/src/pages/WorkbenchPage.tsx`、`FloatingTelemetryHud.tsx`。
- **实测重点**：
  1. **多硬盘显示**：确认 `C:`、`D:`（及外接 U 盘/移动硬盘）均出现在「全部硬盘与分区」卡片区，容量与可用空间和资源管理器一致；顶部总存储卡片在多盘时正确显示「全部磁盘 (N)」汇总。
  2. **实时 CPU 占用**：此前实机截图出现 CPU `0%`，现已改用 Win32 `GetSystemTimes` 差分采样。验证连续 2 次以上采样后在轻载与高载（打开软件/跑渲染）下 CPU% 实时跳动且与任务管理器接近。
  3. **独立 GPU / 显存 / 网速 / 进程 CPU%**：确认 `9950X3D 核显 + RTX 5090 独显` 识别为 `hybrid` 并锁定 RTX 5090（32 GB 完整显存，无 4 GB 截断）、实时 GPU 负载与温度、上下行网速、Top 5 进程真实 CPU%，且单次完整采样耗时保持在 ~600 ms 以内。
  4. **无独显 / AMD 独显兼容性评估**：检查非 NVIDIA 环境下的 `probe_windows_non_nvidia_gpu_usage()` 耗时与容错，确保不会拖慢首屏加载。

### P0-3｜原生 Rust「闲时无感自动保存守护」与落盘核验闭环
- **涉及代码**：`v2/crates/core-autosave/src/idle_engine.rs`、`v2/crates/core-autosave/src/lib.rs`、`v2/apps/desktop/src-tauri/src/commands.rs`、`AutosaveGuardView.tsx`。
- **实测重点**：
  1. **默认安全态**：首次打开为关闭 +「仅观察」模式，后台 0 线程占用。
  2. **三档模式演练**：在真实 Adobe Photoshop / Illustrator 及记事本/VS Code 测试窗口依次验证「仅观察」→「仅提醒」→「自动保存」。
  3. **防抢笔与防误触**：按住鼠标左键拖拽或按住 `Shift/Ctrl/Alt` 时绝不触发；停笔达到阈值（如 3s）仅触发 1 次；持续挂机不重复狂发 `Ctrl+S`；遇到「另存为/导出」弹窗或「未标题/Untitled」草稿自动跳过。
  4. **重启持久化与 L1→L2 核验**：触发若干事件后重启客户端，确认 `autosave-idle-events.json` 历史与累计次数完整保留；若窗口标题含真实文件路径，核验 `L1 (Requested)` → 24s `mtime` 稳定 → `L2 (Updated)` 以及严格 `mtime` 重开核验（修改文件后能拒绝旧核验）。
  5. **UIPI 权限边界（Windows 特有）**：若 Photoshop / Illustrator 以管理员身份运行而工具箱以普通用户运行，`SendInput` 会被 Windows UIPI 拦截——验证错误提示是否清晰可读，必要时优化提示文案。

### P0-4｜高 DPI 屏幕像素吸管 & 一步框选 WinRT OCR
- **涉及代码**：`v2/crates/core-toolkit/src/color.rs`、`v2/crates/core-toolkit/src/ocr.rs`。
- **实测重点**：
  1. **高 DPI 与多显示器吸管**：在 125% / 150% / 200% 缩放及双屏（含副屏在主屏左侧/上方即负坐标场景）下测试屏幕吸管：确认全屏遮罩覆盖全部显示器（`SystemInformation.VirtualScreen`）、鼠标坐标与采样像素 1:1 对准无偏移、右键/Esc 正常退出且不留残影。
  2. **一步框选 OCR**：点击「截屏识字」确认能自动唤起 `ms-screenclip:` 选区工具，框选中文 + 英文混排文字后无需二次粘贴即完成 WinRT 离线识别；确认未安装中文 OCR 语言包时提示用户可操作的安装指引，而非生硬报错。

### P0-5｜桌面快捷方式、全局热键与悬浮窗体验
- **涉及代码**：`v2/crates/core-system/src/shortcut.rs`、`v2/apps/desktop/src-tauri/src/lib.rs`。
- **实测重点**：
  1. **桌面快捷方式**：在工作台与系统维护页测试一键「添加到桌面 / 重新生成 / 移除」，验证普通桌面路径、OneDrive 重定向桌面与中文用户名路径均可正常生成 `.lnk` 并双击拉起。
  2. **全局热键**：在其他全屏/最大化创作软件（Photoshop / 浏览器 / 剪映）处于前台时测试 `Ctrl+Alt+J`（AI 悬浮窗）与 `Ctrl+Alt+H`（设备监测 HUD），核验显隐、置顶、拖动与不抢焦点行为；若热键被其他软件占用时静默降级不崩溃。

### P0-6｜`Ctrl+K` 设计师即时计算器 + 版面网格系统分割计算器 + AI 网格知识库
- **涉及代码**：`designerCalc.ts`、`CommandPalette.tsx`、`layoutGrid.ts`、`LayoutGridCalculator.tsx`、`v2/docs/grid-systems/*.md`、`core-assistant/src/lib.rs`。
- **实测重点**：
  1. **`Ctrl+K` 即时计算**：依次输入 `A4 @300`、`#007AFF`、`#007AFF #FFFFFF`、`3:4 1200`、`24px rem`、`grid 1440 12 24 80`，回车确认结果正确复制到 Windows 剪贴板；依次测试 6 项快捷效率动作。
  2. **版面网格计算器（「设计辅助 → 效率百宝箱 → 版面网格」）**：
     - 切换 11 套预设、5 套经典边距法则（范德格拉夫 9 等分 / 12 等分 / 瑞士非对称 / 中文胶装 / 等边距）、瑞士基线对齐开关、3+4 复合网格与黄金分割叠加。
     - **重点检查 Windows WebView2 文件导出**：测试点击「导出 Illustrator `.jsx` 脚本」与「导出矢量 `.svg`」时，WebView2 中 `Blob + <a download>` 是否能正常弹出下载/保存！**如果 WebView2 默认拦截或静默无反应，请务必改为通过 Tauri 原生保存对话框（`tauri-plugin-dialog` save + Rust 写文件命令）落盘**，并保留自动复制剪贴板作为双重兜底！
     - 若本机装有 Windows 版 Adobe Illustrator，实际运行导出的 `.jsx` 脚本，确认画板参考线坐标与出血框精确无偏移。
  3. **AI 网格知识库检索**：在「智能助手」中提问「范德格拉夫 2:3:4:6 边距怎么算」「瑞士基线网格公式是什么」「Karl Gerstner 58 单位复合网格」，确认本地知识库命中 `grid-systems/*.md` 且打包进 NSIS 安装目录的 `resources/docs/grid-systems/` 完整存在。

### P0-7｜字体管理：未安装字体真字形实时预览 + 临时激活 + 授权清单导出
- **涉及代码**：`FontShelfView.tsx`、`commands.rs`（`read_font_preview_bytes`）、`core-fonts/src/activation.rs`。
- **实测重点**：
  1. 添加一个包含未安装 `.ttf` / `.otf` 中文字体的本地文件夹，确认无需点击「激活」即可渲染真实字形并显示「真字形预览」徽标；检查大字体库（如 50+ 中文字体）滚动流畅度与内存占用（必要时引入 `IntersectionObserver` 按可视区懒加载，避免一次加载 24 个大型中文字体文件卡顿）。
  2. 测试点击「激活 / 停用」（Windows `AddFontResourceExW` + `WM_FONTCHANGE`），验证在 Word / Photoshop / Illustrator 中能实时识别临时激活字体，退出应用后自动卸载不污染系统字体目录。
  3. 测试「导出授权清单」一键复制 Markdown 表格。

### P0-8｜扩展市场一键安装、储存清理与双平台在线更新
- **涉及代码**：`MarketplacePage.tsx`、`core-cleaner/src/lib.rs`、`core-updater/`。
- **实测重点**：
  1. 在「扩展与引擎 → 扩展市场」一键离线安装 `OxiPNG` / `FFmpeg GIF` 官方模板插件，并确认能出现在「插件运行」中。
  2. 用临时测试文件验证储存清理移入 Windows 回收站与从回收站还原（含中文路径、空格路径）。
  3. 测试软件更新检查（GitHub 优先 + 宝塔备用源 `https://toolbox.nichuan.shop/updates/latest.json`）、SHA-256 校验与损坏包拦截。

---

## 3. 公测前必须顺手修复的 Windows 原生体验精修项（强烈建议直接优化）

在上一轮 Windows 实机截图中已经发现以下几处影响真实用户第一印象的细节，建议 Windows 端 Agent 本轮直接修完：

1. **快捷键文案全面去 Mac 化（高优先）**：
   - `Sidebar.tsx` 搜索框内显示 `⌘K`、`CommandPalette.tsx` 导航项显示 `⌘1`–`⌘6`、部分提示文案出现 `⌘S` / `⌘⇧J`——在 `platform === "windows"` 时统一渲染为 **`Ctrl+K`、`Ctrl+1`–`Ctrl+6`、`Ctrl+S`、`Ctrl+Alt+J/H`**，让 Windows 用户感觉这是为 Windows 精心打磨的原生应用而非 Mac 移植品。
2. **Windows 窗口标题栏与滚动条视觉质感**：
   - 核查 `tauri.conf.json` 在 Windows 11 下的窗口表现（必要时新增 `tauri.windows.conf.json` 优化窗口标题栏/圆角/最小尺寸）。
   - 优化 WebView2 默认滚动条样式（`index.css` 补充精致细窄半透明 `::-webkit-scrollbar` 适配浅色/深色主题），消除 Windows 原生粗灰色滚动条的割裂感。
3. **WebView2 导出 `.jsx` / `.svg` 稳健性**：
   - 如 P0-6 所述，实测 `LayoutGridCalculator.tsx` 的文件下载；若 Windows WebView2 行为不够直观，升级为调用原生保存路径选择器写出文件并提示「打开所在文件夹」。
4. **Windows 版隐藏/标注 macOS 专属功能**：
   - 检查「设计辅助 → 转曲还原（Illustrator `.aip`）」页面在 Windows 端的展示：确保清晰标注当前 `.aip` 原生插件仅提供 macOS 版本（或明确说明 Windows 端支持情况），避免 Windows 外部测试用户误以为功能坏了。
5. **高 DPI 多显示器屏幕吸管坐标加固**：
   - 核查 `core-toolkit/src/color.rs` 中 PowerShell WinForms 吸管窗体是否使用 `System.Windows.Forms.SystemInformation.VirtualScreen` 覆盖全部副屏，以及调用 `SetProcessDpiAwarenessContext(-4)`（Per-Monitor V2）确保 150%/200% 混拼显示器下像素取色零偏移。
6. **大中文字库真字形预览内存与性能护栏**：
   - 核查 `FontShelfView.tsx` 连续加载 24 个 10–20MB 中文字体时的峰值内存，必要时改为分批并发 2 个 + `IntersectionObserver` 仅加载进入视口的未安装字体，保证 8GB/16GB 笔记本也丝滑不卡顿。
7. **优雅退出与资源回收**：
   - 验证从托盘「退出创作工具箱」以及点击窗口右上角 `×` 退出时：防休眠子进程（`keep_awake_child`）立即释放（`powercfg /requests` 核验无残留）、闲时守护线程干净退出、任务管理器无僵尸进程。

---

## 4. 面向外部用户发放公测包前的构建与交付清单

当上述实机验收与体验精修全部通过后，请按以下步骤生成 Windows 公测安装包：

```powershell
# 1. 构建 Release NSIS 中文安装包
pnpm --dir apps/desktop tauri build --bundles nsis

# 2. 检查打包资源完整性（确认 docs/grid-systems、plugins、registry、templates 全部随包安装）
# 安装到干净目录或沙盒启动测试：
#   - 首次冷启动速度（目标 < 2 秒）
#   - 桌面快捷方式一键生成与启动
#   - 卸载后是否干净清理
```

### 请向主控（macOS 端）与用户回传的交付物
1. **代码与测试报告**：推送到新分支或合并后说明 commit hash、Rust / Node / 前端测试结果、以及新增/修改了哪些 Windows 体验优化点。
2. **真机实测验收表**：逐项标注 P0-1 至 P0-8 的实测状态（通过 / 已修复 / 已知限制），最好附 2–3 张修复后的 Windows 11 实机关键截图（工作台多硬盘 + CPU/GPU、版面网格计算器、闲时保存或屏幕吸管）。
3. **公测包发放说明（供直接发给测试用户）**：
   - 安装包文件名、版本号、SHA-256 校验值；
   - 未签名公测版遇到 Windows SmartScreen「Windows 已保护你的电脑」时的正常点选步骤（点击「更多信息 → 仍要运行」）；
   - 给测试用户的 5 个重点体验引导任务与问题反馈格式（Windows 版本、显卡型号、DPI 缩放、复现步骤与截图）。
