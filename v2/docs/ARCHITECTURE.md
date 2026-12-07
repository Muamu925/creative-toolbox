# 创作工具箱 v2 · 整体架构与演进路线

## 1. 产品定位与三圈模型

创作工具箱 v2 不再做“大而全的单体软件”，而是定位于**极简微内核 + 按需开关的共创插件平台**：

| 层级 | 定位与职责 | 代表能力 |
| --- | --- | --- |
| **内圈 · 稀缺王牌自研** | 解决全网缺少免费好用替代品的真实高频痛点，彼此形成数据联动 | ① 防崩自动保存守护（复用独立原生 Swift/Win32 守护端）<br>② 全应用通用时区与环境启动器（联动 `cc-switch` / `cockpit-tools`）<br>③ 本地字体架（分组 / 未安装字体临时激活 / 字形指纹索引）<br>④ 自研 Illustrator 原生 `.aip` 插件（转曲文字还原 + 文本合并 + 宿主内保存） |
| **中圈 · 声明式插件二次封装** | 把 GitHub 上只有命令行或散落脚本的优秀工具变成拖拽即用的统一界面 | `vtracer` 位图转矢量、`FFmpeg` 抽帧/转 GIF、`rembg` 抠图、`gallery-dl`/`yt-dlp` 素材采集归档、AI/PS `.jsx` 实用脚本 |
| **外圈 · 外部开源工具托管** | 不重复造轮子，直连官方 GitHub Releases 实现发现、本机探测、校验下载与统一启动 | `codexTimeZoneRev`、`cc-switch`、`cockpit-tools`、`BeeRef`、`LosslessCut`、`Upscayl`（Illustrator 转曲还原改由内圈自研原生 `.aip` 插件直接深度适配） |

## 2. 技术栈与分层

- **桌面主壳（`apps/desktop`）**：Tauri 2 + React + TypeScript + Tailwind CSS v4。负责统一导航、全局搜索、文件智能拖放、锅巴式自动配置表单、外置神器库、插件集市与引擎管理。
- **跨平台核心（`crates/`）**：纯 Rust 编写，零 GUI 依赖，可独立进行单元测试：
  - `core-plugin`：`ct-plugin.json` v1 校验、内置 + 用户双目录热扫描、本地插件导入、原子持久化状态与配置。
  - `core-runtime`：图吧外置神器探测与安全启动、SHA-256 校验下载与防 Zip Slip 解压、无 shell 注入风险的参数插值执行器、以及内置 Rust 原生引擎（`builtin:vtracer`、`builtin:image-inspect`）。
- **独立原生扩展层（与主程序解耦）**：
  - `autosave-daemon`：独立轻量守护进程（macOS 沿用已验收的 Swift `Autosave Lite`；Windows 按同协议实现轻量 Win32 托盘），与主壳通过只读本地状态文件通信，避免主界面更新导致系统辅助功能/输入监控权限失效。
  - `illustrator-aip`：跨平台原生 `.aip` 插件，内嵌 WebKit / WebView2 面板并复用前端组件，与本地字体架联动完成未安装字体的比对与临时激活。

## 3. 五阶段开发顺序

1. **Phase 0（已完成规划并启动）**：安装 Rust / pnpm 工具链，在 `v2/` 下隔离初始化工程与双端 CI 模板。
2. **Phase 1（当前阶段）**：落地 Tauri 2 微内核壳、`ct-plugin.json` v1 协议、热扫描与导入、锅巴式 `SchemaForm`、Runtime Manager、图吧外置神器探测与启动、以及 `vtracer-svg` / `image-inspector` 示范插件。
3. **Phase 2**：全应用通用时区与环境启动器（`core-launcher`），支持 120+ IANA 时区、进程级 `TZ`/代理/配置隔离与 `cc-switch` / `cockpit-tools` 切号档案联动。
4. **Phase 3**：接入独立防崩自动保存守护端 + 构建本地字体架（分组、未安装字体临时激活、字形索引）。
5. **Phase 4**：自研跨平台 Illustrator 原生 `.aip` 插件（宿主加载验证 → 转曲还原联动字体架 → 文本合并 → 宿主内保存）。
6. **Phase 5**：无感素材采集归档插件（真实本地目录）+ `create-ct-plugin` 脚手架 + 社区索引仓库发布。

## 4. 面向 AI Agent / MCP 与内置助手的能力预留

- **本地 MCP Server 暴露**：所有插件的输入文件类型、配置项 Schema 与权限均在 `ct-plugin.json` 中以标准 JSON 结构声明。后续可在 `crates/` 增加轻量的本地 MCP Server 适配层，将用户启用的插件暴露为标准 Tool，供 Codex / Claude / Antigravity 等外部 AI 客户端调用。
- **内置 BYOK 助手（DeepSeek Harness / OpenAI 兼容协议）**：
  - **自带密钥（BYOK）**：由用户在本地配置自己的 DeepSeek API Key / Base URL / 模型名称（支持任意 OpenAI 兼容接口），密钥仅存储于本机系统凭证库或受保护的本地配置，不内置公共 Key、不经第三方中转。
  - **上下文来源（只读优先）**：助手在本地读取已安装插件的 `ct-plugin.json` 清单、参数 Schema、外部工具目录与编写好的使用说明文档，解答工具箱用法与设计工作流问题。
  - **安全执行边界**：默认仅执行只读文档检索与方案建议；若后续扩展至触发插件动作或修改配置，必须复用与 `core-launcher` 一致的两阶段预检与显式用户确认机制。
