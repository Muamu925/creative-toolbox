# 创作工具箱 v2 · Creative Toolbox v2

面向设计师与 AI 时代创作者的**跨平台（macOS + Windows）开源工作台与插件平台**，采用 **Tauri 2（Rust 微内核 + React 19 / TypeScript / Tailwind v4）+ 原生扩展** 架构，全程遵循 **MIT** 许可。

## 核心能力全景

- **工作台**：实时设备健康监测（Apple Silicon 深度传感器 / Windows CIM 遥测）、创作软件屏幕时间与休息提醒、安全储存清理（仅移入废纸篓/回收站，支持 Dry-Run 预演）、系统维护（防休眠守护、本机 TCP 端口治理、应用残留审计、Homebrew / Winget 更新检测）与桌面悬浮监测 HUD。
- **设计辅助**：Illustrator 原生自动保存三级证据守护、字体架与会话级临时激活、转曲文字离线还原（macOS `CTTextRecovery.aip` 原生插件）与设计师效率百宝箱（剪贴板历史 + 追踪参数净化 + 印前片段、素材暂存架、屏幕取色 `HEX/RGB/HSL/CMYK`、离线 OCR 识字）。
- **AI 效率**：跨应用单进程 IANA 时区隔离启动器 + 双形态全局 AI 助手（应用内液态玻璃抽屉 + 独立常驻桌面悬浮窗，支持 DeepSeek / OpenAI 兼容 BYOK 流式思考）。
- **插件与外部工具**：内置无依赖图像格式批量转换、VTracer 位图转 SVG、图像体检等插件；支持社区插件清单协议 `ct-plugin.json v1` 与严选开源外置神器一键探测启动（Windows 端按产品边界排除切号类工具）。
- **双平台在线更新**：原生 Rust `core-updater` 引擎，自动识别 `darwin-aarch64` / `darwin-x86_64` / `windows-x86_64` / `windows-aarch64`；支持 **GitHub Releases 优先 → 个人服务器自动回退 → 自定义 HTTPS 源**，全程强制 HTTPS + SHA-256 校验与原子回滚。

## 目录结构

```text
v2/
├── Cargo.toml                 # Rust Workspace（10 个微内核 Crate + Tauri 桌面壳）
├── package.json               # pnpm Workspace 统一脚本
├── crates/
│   ├── core-plugin/           # 插件清单校验、双目录扫描与原子持久化
│   ├── core-runtime/          # 外置工具/引擎管理与内置图像/SVG 执行器
│   ├── core-launcher/         # 单进程 IANA 时区隔离启动与 Hook 指纹审批
│   ├── core-autosave/         # 自动保存三级证据与 Illustrator 心跳桥接
│   ├── core-fonts/            # SFNT 解析、临时字体激活与共享字形索引
│   ├── core-system/           # macOS / Windows 硬件监测与创作时长统计
│   ├── core-assistant/        # BYOK 流式 AI 助手与本地文档检索
│   ├── core-cleaner/          # macOS / Windows 安全缓存清理（移入废纸篓/回收站）
│   ├── core-toolkit/          # 剪贴板、素材暂存架、取色、离线 OCR 与系统维护
│   └── core-updater/          # 双平台多源在线更新与 .aip 同步检测
├── plugins/                   # 内置插件（image-batch-convert / image-inspector / vtracer-svg 等）
├── registry/                  # 外部工具清单与社区插件索引
├── native-extensions/         # Adobe Illustrator 2026 C++17 原生插件源码（macOS）
├── scripts/                   # 插件校验与双平台 release-pack.mjs 发版脚本
├── docs/                      # 架构设计、在线更新指南、Windows 移交与上游关注清单
└── apps/desktop/              # Tauri 2 + React Liquid Glass × Watermelon 桌面端
```

## 快速开发与构建

```bash
# 1. 安装前端依赖（在 v2/ 目录执行）
pnpm install

# 2. 全量 Rust 格式、严格 Clippy 与离线回归测试（106 项默认通过）
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked

# 3. 前端类型检查、按需分包构建与插件清单校验
pnpm --dir apps/desktop typecheck
pnpm --dir apps/desktop build
node scripts/validate-plugins.mjs

# 4. 启动桌面端开发模式
pnpm dev

# 5. 正式构建（通用跨平台命令）
pnpm --dir apps/desktop tauri build

# 若 macOS 本机已用 Illustrator 2026 SDK 编译出 CTTextRecovery.aip，使用叠加配置打包：
pnpm build:macos-aip
```

数据目录默认位于系统应用数据目录下的 `CreativeToolboxV2`，可通过 `CT_V2_DATA_DIR` 指定隔离目录用于开发与测试。

## 核心文档导航

- [Windows 端开发、实机测试与打包移交文档](docs/WINDOWS_HANDOFF.md)
- [在线更新架构与宝塔服务器托管指南](docs/ONLINE_UPDATER_GUIDE.md)
- [双平台 GitHub Actions 发版模板](docs/CI_RELEASE_WORKFLOW.example.yml)
- [开源项目借鉴与上游关注清单](docs/UPSTREAM_REFERENCES.md)
- [整体架构与演进路线](docs/ARCHITECTURE.md)
- [插件协议规范 ct-plugin.json v1](docs/PLUGIN_SPEC.md)
- [全阶段审阅交接记录](docs/REVIEW_HANDOFF_2026-12-07.md)
