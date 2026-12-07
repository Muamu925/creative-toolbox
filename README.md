<div align="center">

<img src="v2/apps/desktop/src-tauri/icons/128x128@2x.png" alt="Creative Toolbox v2" width="88" height="88" />

# 创作工具箱 · Creative Toolbox v2

**面向设计师与 AI 时代创作者的跨平台开源效率工作台**

*把高频设计辅助、原生安全守护、AI 协作与可插拔插件生态，装进一个极速轻量的桌面空间。*

<p>
  <a href="https://github.com/Muamu925/creative-toolbox/releases/latest">
    <img src="https://img.shields.io/github/v/release/Muamu925/creative-toolbox?style=for-the-badge&color=007AFF&label=Release" alt="Latest Release" />
  </a>
  <a href="https://github.com/Muamu925/creative-toolbox/actions/workflows/ci-v2.yml">
    <img src="https://img.shields.io/github/actions/workflow/status/Muamu925/creative-toolbox/ci-v2.yml?style=for-the-badge&label=CI%20macOS%20%2B%20Windows" alt="CI Status" />
  </a>
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/License-MIT-34C759?style=for-the-badge" alt="MIT License" />
  </a>
  <img src="https://img.shields.io/badge/Tauri%202%20%C2%B7%20Rust%20%C2%B7%20React%2019-111827?style=for-the-badge" alt="Tech Stack" />
</p>

<p>
  <a href="https://github.com/Muamu925/creative-toolbox/releases/latest"><strong>立即下载 v2.0.0</strong></a> ·
  <a href="#为什么选择创作工具箱-v2">核心能力</a> ·
  <a href="#5-分钟参与插件共创">参与共创</a> ·
  <a href="v2/README.md">开发文档</a> ·
  <a href="v2/docs/ONLINE_UPDATER_GUIDE.md">在线更新</a> ·
  <a href="https://github.com/Muamu925/creative-toolbox/issues">反馈与建议</a>
</p>

</div>

---

## 为什么选择创作工具箱 v2？

设计师与创作者的日常往往被割裂在十几个零散工具之间：做图怕崩没保存、找字体缺授权、转曲忘留原稿、导出大图电脑休眠、清理缓存怕误删、还要频繁切换 AI 与命令行小工具。

**创作工具箱 v2** 采用 **Tauri 2 + Rust 10 Crate 微内核 + React 19** 彻底重构，把这些高频痛点凝练为**离线优先、本地可验证、开放可扩展**的一体化工作台：

| 极速轻量 | 离线与安全优先 | 开放插件生态 |
| :--- | :--- | :--- |
| 原生 Rust 后端 + 前端按需懒加载，核心入口仅数十 KB，常驻内存低、启动瞬开。 | 清理操作默认移入系统废纸篓/回收站并支持预演；OCR、转图、SVG 矢量化纯本地完成，数据不出本机。 | 统一 `ct-plugin.json v1` 插件协议，无需写 Rust 即可把脚本或 CLI 封装成可视化工具与社区共享。 |

---

## 核心能力全景

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>1. 创作工作台 &amp; 设备健康</h3>
      <ul>
        <li><strong>实时硬件监测（独立 CPU / GPU）</strong>：Apple Silicon 统一内存与 Windows 独立 CPU / 独立显卡（64 位显存、双显卡独显锁定、温度、实时网速与进程负载）分离采集，支持桌面悬浮监测 HUD。</li>
        <li><strong>专注时长与护眼提醒</strong>：按设计 / 音视频 / AI 分类统计每日创作时长，连续高强度专注时温和提醒休息。</li>
        <li><strong>安全储存清理</strong>：白名单扫描 Adobe / Figma / 剪映 / 开发缓存与大文件，支持 Dry-Run 预演，清理仅移入系统废纸篓或回收站，随时可还原。</li>
        <li><strong>系统维护与快捷启动</strong>：渲染导出防休眠守护、一键创建/管理桌面快捷方式、本机 TCP 监听端口一键释放、应用残留审计、Homebrew / Winget 过期包只读检测。</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>2. 设计与印前辅助</h3>
      <ul>
        <li><strong>闲时无感自动保存守护（Ai / Ps / 通用软件）</strong>：双端原生键鼠空闲检测，绘图拖拽时静默避让、停笔自动落盘（自动跳过弹窗与未命名草稿），搭配三级落盘证据核验（L0–L3）。</li>
        <li><strong>字体架与会话临时激活</strong>：扫描本地未安装字体目录、分组管理与商用授权标注，按需临时激活不污染系统字体库。</li>
        <li><strong>转曲文字离线还原</strong>：配套 macOS Illustrator 2026 原生插件（<code>CTTextRecovery.aip</code>），矢量直栅格 + 离线 Vision 识字 + CoreText 字形比对，自动保留隐藏备份层与填色。</li>
        <li><strong>设计师效率百宝箱</strong>：剪贴板历史（URL 净化与印前片段）、素材暂存架、macOS/Windows 高 DPI 屏幕吸管取色（<code>HEX / RGB / HSL / CMYK</code>）与一步框选离线 OCR 识字。</li>
      </ul>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>3. AI 效率 &amp; 环境启动</h3>
      <ul>
        <li><strong>双形态全局 AI 助手</strong>：支持应用内液态玻璃抽屉（<code>⌘J</code> / <code>Ctrl+J</code>）与独立置顶桌面迷你悬浮窗（Windows 支持全局 <code>Ctrl+Alt+J</code> 随时呼出）；自带本地文档检索，兼容 DeepSeek / OpenAI 等 BYOK 流式思考模型。</li>
        <li><strong>单进程时区隔离启动</strong>：按应用档案独立注入 IANA 时区、代理与隔离数据目录，不改动系统全局时钟，并支持 Hook SHA-256 指纹审批。</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>4. 插件运行器 &amp; 自动在线更新</h3>
      <ul>
        <li><strong>内置插件 + 扩展市场一键安装</strong>：内置批量转 WebP / VTracer 矢量化 / 图像体检，扩展市场支持一键安装 OxiPNG 无损压缩、FFmpeg 高清 GIF 等官方扩展。</li>
        <li><strong>精选外置开源神器聚合</strong>：自动探测本机已安装开源设计/剪辑/超分工具，一键直达官方 Releases 与本地启动。</li>
        <li><strong>双平台多源在线更新</strong>：自动识别 macOS / Windows 架构，支持 GitHub Releases 优先与国内备用静态源自动回退，强制 SHA-256 校验与失败自动回滚。</li>
      </ul>
    </td>
  </tr>
</table>

---

## 技术架构一览

```mermaid
flowchart LR
    UI["React 19 + Tailwind v4<br/>Liquid Glass 桌面端 & 悬浮窗"] -->|Tauri 2 IPC| KERNEL["Tauri 桌面壳<br/>86 项受控命令 · 极简托盘"]
    KERNEL --> CORE1["core-plugin / core-runtime<br/>插件生态 · 批量转图 · VTracer"]
    KERNEL --> CORE2["core-system / core-cleaner<br/>硬件监测 · 创作时长 · 安全清理"]
    KERNEL --> CORE3["core-autosave / core-fonts<br/>自动保存证据 · 字体架临时激活"]
    KERNEL --> CORE4["core-toolkit / core-launcher / core-assistant<br/>效率百宝箱 · 时区隔离 · BYOK AI"]
    KERNEL --> UPDATER["core-updater<br/>GitHub 优先 → 备用源自动回退 · SHA-256"]
    CORE3 <-->|原子 JSON 桥接| AIP["CTTextRecovery.aip<br/>Illustrator 2026 C++17 原生扩展"]
```

---

## 获取与安装

| 平台 | 当前状态 | 获取方式 |
| :--- | :--- | :--- |
| **macOS (Apple Silicon)** | v2.0.0 已发布 | 下载 [CreativeToolbox-v2_2.0.0_macOS-arm64.dmg](https://github.com/Muamu925/creative-toolbox/releases/tag/v2.0.0) 拖入「应用程序」 |
| **Windows (x64)** | v2.0.0 已发布 | 下载 [creative-toolbox-v2_2.0.0_windows-x86_64-setup.exe](https://github.com/Muamu925/creative-toolbox/releases/tag/v2.0.0) 双击向导安装（默认创建桌面快捷方式） |

> 客户端内置在线更新器，安装后可在 **扩展与引擎 → 软件更新** 中一键检查并平滑升级至最新正式版或测试版。

---

## 5 分钟参与插件共创

我们希望「创作工具箱」成为设计师与开发者共同打磨的开源工具集市。你可以通过多种方式参与共创：

### 方式一：贡献一个社区插件（无需编写 Rust）

```bash
cd v2
# 1. 一键生成标准插件脚手架
node scripts/create-ct-plugin.mjs --id my-design-tool --name "我的设计小工具"

# 2. 按需编辑 ct-plugin.json 声明输入文件、表单参数与执行命令
# 3. 运行清单校验并提交 PR 收录至 v2/registry/plugins-index.json
node scripts/validate-plugins.mjs
```

- 完整协议与字段说明：[插件协议规范 `ct-plugin.json v1`](v2/docs/PLUGIN_SPEC.md)
- 可直接复用的官方模板：[FFmpeg 转 GIF](v2/templates/ffmpeg-to-gif) · [Oxipng 无损压缩](v2/templates/oxipng-optimize) · [Illustrator 画板整理脚本](v2/templates/illustrator-artboard-tidy)

### 方式二：参与核心功能开发与跨平台打磨

```bash
git clone https://github.com/Muamu925/creative-toolbox.git
cd creative-toolbox/v2
pnpm install

# 全量校验（Rust 格式、严格 Clippy、106 项单测 + 前端构建 + 插件清单校验）
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
pnpm --dir apps/desktop typecheck && pnpm --dir apps/desktop build
node scripts/validate-plugins.mjs

# 启动桌面开发模式
pnpm dev
```

欢迎认领与探讨以下方向：
- **高频设计 / 印前 / 音视频社区插件**（格式转换、PDF 印前预检、动效压缩、命名批处理等）
- **Windows 11 原生体验打磨**（Mica 材质、GPU 遥测、WinRT 截图 OCR 与高 DPI 交互优化）
- **设计软件生态扩展**（Photoshop / Figma / Blender 等更多宿主软件的守护与联动能力）

---

## 文档与开源致谢

- **核心文档**：[v2 工程指南](v2/README.md) · [系统架构](v2/docs/ARCHITECTURE.md) · [插件协议规范](v2/docs/PLUGIN_SPEC.md) · [在线更新与多源托管](v2/docs/ONLINE_UPDATER_GUIDE.md) · [Windows 端开发移交](v2/docs/WINDOWS_HANDOFF.md)
- **历史版本归档**：v0.10 Python/PySide 版本保留在 [`legacy/v0.10`](https://github.com/Muamu925/creative-toolbox/tree/legacy/v0.10) 分支；macOS 原生轻量版见 [`codex/autosave-lite`](https://github.com/Muamu925/creative-toolbox/tree/codex/autosave-lite) 分支。
- **开源灵感与致谢**：本项目在演进过程中参考并致敬了多个优秀的开源项目，详见 [开源借鉴与持续关注清单](v2/docs/UPSTREAM_REFERENCES.md)。

## 许可证与反馈

本项目遵循 [MIT 许可证](LICENSE) 开源。如果这个工具帮到了你，欢迎点一颗 **Star** 支持，或通过 [Issues](https://github.com/Muamu925/creative-toolbox/issues) / [CONTRIBUTING.md](CONTRIBUTING.md) 与我们一起完善它！

<details>
<summary>GitHub Star 历史</summary>

[![Creative Toolbox 的 GitHub Star 历史](https://api.star-history.com/chart?repos=Muamu925/creative-toolbox&type=date&legend=top-left)](https://www.star-history.com/?repos=Muamu925%2Fcreative-toolbox&type=date)

</details>
