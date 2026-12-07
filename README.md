# 创作工具箱 · Creative Toolbox v2

面向设计师与 AI 时代创作者的**跨平台（macOS + Windows）开源工作台与插件平台**，采用 **Tauri 2（Rust 微内核 + React 19 / TypeScript）+ 原生扩展** 架构，遵循 **MIT** 许可。

[下载 v2.0.0（GitHub Releases）](https://github.com/Muamu925/creative-toolbox/releases/tag/v2.0.0) · [v2 工程说明](v2/README.md) · [Windows 端移交与开发指南](v2/docs/WINDOWS_HANDOFF.md) · [在线更新与备用源指南](v2/docs/ONLINE_UPDATER_GUIDE.md) · [开源借鉴清单](v2/docs/UPSTREAM_REFERENCES.md) · [旧版 v0.10 归档分支](https://github.com/Muamu925/creative-toolbox/tree/legacy/v0.10)

---

## v2.0.0 核心亮点

| 模块 | 核心能力 |
| --- | --- |
| **工作台 & 设备健康** | Apple Silicon 深度硬件监测 / Windows 原生 CIM 遥测、创作软件屏幕时间与休息提醒、独立桌面悬浮监测 HUD、安全储存清理（仅移入系统废纸篓/回收站，支持 Dry-Run 预演）、长任务防休眠守护、本机 TCP 端口治理、应用残留审计与 Homebrew / Winget 过期检测 |
| **设计辅助 & 原生扩展** | Illustrator 原生自动保存三级证据守护（L0–L3）、字体架分组/授权标注与临时激活、macOS Illustrator 2026 转曲文字离线还原（`CTTextRecovery.aip`）、设计师效率百宝箱（剪贴板历史 + 追踪参数净化 + 印前片段、素材暂存架、屏幕取色 `HEX/RGB/HSL/CMYK`、离线 OCR 识字） |
| **AI 效率 & 插件生态** | 跨应用单进程 IANA 时区隔离启动器、双形态全局 AI 助手（应用内液态玻璃抽屉 + 独立常驻桌面悬浮窗，支持 BYOK DeepSeek / OpenAI 兼容流式思考）、内置零依赖批量转图与 VTracer 位图转 SVG、社区插件协议 `ct-plugin.json v1` 与外置开源神器聚合 |
| **双平台自动在线更新** | 内置 Rust `core-updater` 引擎，自动识别 `darwin-aarch64` / `darwin-x86_64` / `windows-x86_64` / `windows-aarch64`；默认 **GitHub Releases 优先 → 个人静态服务器自动回退 → 自定义 HTTPS 清单**，强制 SHA-256 校验、防路径穿越安全解包与原子回滚 |

> **平台产品边界说明**：
> - 本项目定位为桌面插件工作台，**不做状态栏实时数值工具**（仅保留极简托盘图标入口）。
> - **Windows 端明确不包含切号类工具**（`CC Switch`、`Cockpit Tools` 等已在后端与前端按目标平台完全排除）；Windows 真机调优与 NSIS 安装包构建指引见 [v2/docs/WINDOWS_HANDOFF.md](v2/docs/WINDOWS_HANDOFF.md)。

---

## 快速开发（位于 `v2/` 目录）

```bash
cd v2
pnpm install

# Rust 格式、严格 Clippy 与 106 项离线单测
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked

# 前端类型检查、按需懒加载分包构建与插件清单验证
pnpm --dir apps/desktop typecheck
pnpm --dir apps/desktop build
node scripts/validate-plugins.mjs

# 启动桌面开发模式
pnpm dev
```

---

## 仓库目录与历史版本说明

- **`v2/`**：当前主线工程 **Creative Toolbox v2.0.0**（Tauri 2 + 10 个 Rust Crate + React 19 + Illustrator 2026 C++17 原生扩展源码）。
- **根目录旧版文件 / [`legacy/v0.10`](https://github.com/Muamu925/creative-toolbox/tree/legacy/v0.10) 分支**：保留 Python / PySide 时期（v0.10.x）的历史源码作为参考；原生 macOS 菜单栏轻量版见 [`codex/autosave-lite`](https://github.com/Muamu925/creative-toolbox/tree/codex/autosave-lite) 分支。

## 反馈与许可

- [提交 Issue 反馈](https://github.com/Muamu925/creative-toolbox/issues) · [贡献指南](CONTRIBUTING.md) · [MIT 许可证](LICENSE)

<details>
<summary>GitHub Star 历史</summary>

[![Creative Toolbox 的 GitHub Star 历史](https://api.star-history.com/chart?repos=Muamu925/creative-toolbox&type=date&legend=top-left)](https://www.star-history.com/?repos=Muamu925%2Fcreative-toolbox&type=date)

</details>
