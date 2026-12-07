<div align="center">

# 创作工具箱 v2 · Creative Toolbox v2

**为设计师与 AI 时代创作者打造的轻量级跨平台开源工作台**

[![Release](https://img.shields.io/github/v/release/Muamu925/creative-toolbox?style=flat-square&color=007AFF&label=Release)](https://github.com/Muamu925/creative-toolbox/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-34C759?style=flat-square)](../LICENSE)
[![Platform](https://img.shields.io/badge/Platform-macOS%20%7C%20Windows-5856D6?style=flat-square)](#快速开发与构建)
[![Stack](https://img.shields.io/badge/Built%20with-Tauri%202%20%C2%B7%20Rust%20%C2%B7%20React%2019-FF9500?style=flat-square)](#架构与目录结构)

*原生 Rust 微内核 · 离线优先 · 可插拔社区插件生态 · 极简液态玻璃交互*

</div>

---

## 核心特性

- **工作台与设备健康**：Apple Silicon / Windows 硬件实时监测、独立桌面悬浮监测 HUD、创作软件时长统计与护眼休息提醒、安全储存清理（仅移入系统废纸篓/回收站，支持 Dry-Run 预演）、长任务防休眠守护、本机端口治理与软件依赖更新检测。
- **设计与印前辅助**：Illustrator 原生自动保存守护与三级落盘证据（L0–L3）、字体架分组/商用授权标注与会话级临时激活、macOS Illustrator 2026 转曲文字离线还原（`CTTextRecovery.aip`）、剪贴板历史与追踪参数净化、素材暂存架、屏幕取色（`HEX / RGB / HSL / CMYK`）及本机离线 OCR 识字。
- **AI 效率与双形态助手**：单进程 IANA 时区隔离启动器；内置应用内液态玻璃抽屉 + 独立置顶桌面 AI 悬浮窗，支持 BYOK（DeepSeek / OpenAI 兼容接口）实时流式输出与深度思考折叠。
- **开放插件生态与多源在线更新**：内置零依赖批量图片转换（WebP/JPG/PNG + 缩放）、VTracer 位图转 SVG 与图像体检；开放 JSON 协议 `ct-plugin.json v1`，5 分钟即可编写并共享新工具；内置原生 `core-updater`，支持 GitHub Releases 与备用静态源自动回退、SHA-256 严格校验与原子升级。

---

## 架构与目录结构

```text
v2/
├── Cargo.toml                 # Rust Workspace（10 个微内核 Crate + Tauri 2 桌面壳）
├── crates/
│   ├── core-plugin/           # 插件清单校验、双目录扫描与原子持久化
│   ├── core-runtime/          # 外部工具/引擎探测与内置图像/SVG 执行器
│   ├── core-launcher/         # 单进程 IANA 时区隔离启动与 Hook 指纹审批
│   ├── core-autosave/         # 自动保存三级证据与 Illustrator 心跳桥接
│   ├── core-fonts/            # SFNT 解析、临时字体激活与共享字形索引
│   ├── core-system/           # macOS / Windows 硬件监测与创作时长统计
│   ├── core-assistant/        # BYOK 流式 AI 助手与本地文档检索
│   ├── core-cleaner/          # macOS / Windows 安全缓存清理（移入废纸篓/回收站）
│   ├── core-toolkit/          # 剪贴板、暂存架、取色、离线 OCR 与系统维护
│   └── core-updater/          # 双平台多源在线更新与 .aip 同步检测
├── plugins/                   # 内置示范插件（与社区用户插件共用同一协议）
├── templates/                 # 社区插件脚手架模板（FFmpeg / Oxipng / Illustrator JSX）
├── registry/                  # 外部开源神器清单与社区插件索引
├── native-extensions/         # Adobe Illustrator 2026 C++17 原生插件源码
├── scripts/                   # 插件脚手架、清单校验与双平台发版打包脚本
├── docs/                      # 架构、插件规范、在线更新与移交文档
└── apps/desktop/              # Tauri 2 + React 19 + Tailwind v4 桌面端
```

---

## 快速开发与构建

```bash
# 1. 安装前端依赖（在 v2/ 目录执行）
pnpm install

# 2. Rust 格式、严格零警告 Clippy 与离线测试
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked

# 3. 前端类型检查、按需懒加载构建与插件清单验证
pnpm --dir apps/desktop typecheck
pnpm --dir apps/desktop build
node scripts/validate-plugins.mjs

# 4. 启动桌面开发模式（可使用 CT_V2_DATA_DIR 指定独立测试数据目录）
pnpm dev

# 5. 跨平台正式构建
pnpm --dir apps/desktop tauri build

# 若 macOS 本机已通过 Illustrator 2026 SDK 编译 CTTextRecovery.aip，使用叠加配置打包：
pnpm build:macos-aip
```

---

## 参与插件共创

一行命令生成标准插件骨架，无需编写 Rust 代码即可接入「创作工具箱」：

```bash
node scripts/create-ct-plugin.mjs --id my-design-tool --name "我的设计小工具"
node scripts/validate-plugins.mjs
```

详细规范请查阅 [插件协议规范 ct-plugin.json v1](docs/PLUGIN_SPEC.md)，欢迎提交 PR 将你的高频小工具收录至 `registry/plugins-index.json`！

## 相关文档

- [整体架构与演进路线](docs/ARCHITECTURE.md)
- [插件协议规范 ct-plugin.json v1](docs/PLUGIN_SPEC.md)
- [在线更新与多源托管指南](docs/ONLINE_UPDATER_GUIDE.md)
- [Windows 端开发与打包移交文档](docs/WINDOWS_HANDOFF.md)
- [开源致谢与持续关注清单](docs/UPSTREAM_REFERENCES.md)
