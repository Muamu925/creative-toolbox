# 开源项目借鉴与持续关注清单（Upstream Watchlist）

本清单记录「创作工具箱 v2」在架构设计、原生 macOS 体验、硬件监测、储存清理、状态栏控制中心及 Illustrator 矢量文字还原等方向所参考或联动的优秀开源项目，便于后续跟踪上游更新并持续吸收改进。

> **许可证合规说明**：本仓库采用 **MIT** 许可。对 MIT 许可项目可直接借鉴其数据结构与实现思路；对 **GPL-3.0** 或 **Apache-2.0 + Commons Clause** 项目，本仓库**仅吸收产品交互理念、白名单规范与架构设计，核心代码均以原生 Rust / C++17 / TypeScript 独立重写**，确保许可证边界清晰合规。

---

## 1. macOS 效率工具箱与硬件监测参考

| 项目 | 仓库地址 | 许可证 | 借鉴内容 | 后续重点关注方向 |
| --- | --- | --- | --- | --- |
| **Vorssaint Utils** | https://github.com/vorssaint/vorssaint-utils | GPL-3.0 | 吸收其工具箱功能矩阵（剪贴板历史 + 净化追踪 URL + 文本片段、素材暂存架、屏幕取色 `HEX/RGB/HSL/CMYK`、离线 Vision 截屏识字与二维码、零依赖批量图片格式转换与缩放、应用残留审计、TCP 端口管理、Homebrew 更新检查、防休眠 `caffeinate` 与健康阈值提醒），**不采用状态栏常驻形态**，全部以 MIT 原创 Rust/React 重写并收纳于工具箱主界面 | 工具箱模块演进、剪贴板/OCR/取色体验与 macOS 新版本系统 API 适配 |
| **Stats** | https://github.com/exelban/stats | MIT | Apple Silicon P/E 核与芯片型号采集、内存分项（活跃/联动/压缩/Swap 与压力等级）、电池健康度/循环次数/温度/适配器瓦数、实时网速与高负载进程排行 | 新一代 Apple Silicon（M5/M6）SMC 与温度/功耗传感器适配 |

---

## 2. macOS 安全储存清理与空间分析

| 项目 | 仓库地址 | 许可证 | 借鉴内容 | 后续重点关注方向 |
| --- | --- | --- | --- | --- |
| **PureMac** | https://github.com/momenbasel/PureMac | MIT | 零遥测纯本地清理、Dry-Run 预览、用户级删除优先移入 macOS 废纸篓（可还原）、Xcode/Homebrew 缓存规则 | 新版 macOS 系统缓存路径变化与安全白名单更新 |
| **Mole** | https://github.com/tw93/mole | GPL-3.0 | 面向开发与创意用户的深度缓存分类、预演（Dry-Run）体验、大文件与磁盘空间分析 | 新增主流应用（Adobe / Figma / AI IDE）缓存目录识别规则 |
| **Pearcleaner** | https://github.com/alienator88/pearcleaner | Apache-2.0 (Commons Clause) | 应用残留目录定位思路与极简原生交互 | macOS 应用容器（`~/Library/Containers`、`Group Containers`）结构变动 |

---

## 3. 桌面悬浮 AI 助手与交互形态

| 项目 | 仓库地址 | 许可证 | 借鉴内容 | 后续重点关注方向 |
| --- | --- | --- | --- | --- |
| **Cherry Studio** | https://github.com/CherryHQ/cherry-studio | AGPL-3.0 | 独立置顶迷你问答窗、多模型 BYOK 切换、DeepSeek `reasoning_content` 深度思考折叠展示 | 新模型推理流式协议、本地知识库 RAG 体验优化 |
| **Watermelon UI** | https://ui.watermelon.sh | Registry / MIT | `contextual-ai-bar`（自适应上下文输入条）、`floating-disclosure`（弹簧形变浮层）、`task-widget-disclosure`（悬浮 HUD 展开/收起）、`credit-usage-card`（分段空间占比条） | 新版 Liquid Glass 微动效与无障碍焦点过渡组件 |

---

## 4. Illustrator 原生扩展与生态工具

| 项目 | 仓库地址 | 许可证 | 借鉴内容 | 后续重点关注方向 |
| --- | --- | --- | --- | --- |
| **字醒 · ZiXing** | 开源 Illustrator 转曲还原参考 | 见原仓库 | Illustrator 原生 `.aip` 转曲文字恢复思路；我们在其之上以 C++17 完全重构为 `CTTextRecovery.aip`，新增矢量贝塞尔直栅格、Apple Vision 离线中英识别、CoreText 未安装本地字体比对、隐藏备份图层与原生定时自动保存守护 | Adobe Illustrator 新版 SDK 套件版本变动与 CJK 竖排还原 |
| **VTracer** | https://github.com/visioncortex/vtracer | MIT | 已作为原生 Rust crate 内置进 `core-runtime`，实现离线位图转矢量 SVG | 矢量拟合精度与颜色量化算法更新 |
| **CC Switch** | https://github.com/farion1231/cc-switch | MIT | 外部工具联动：多 AI CLI Provider / MCP 快速切换 | 新版配置文件路径与 CLI 工具支持 |
| **BeeRef** | https://github.com/rbreu/beeref | GPL-3.0 | 外部工具联动：轻量无边框参考图画板 | macOS Apple Silicon 打包更新 |
| **LosslessCut** | https://github.com/mifi/lossless-cut | GPL-2.0 | 外部工具联动：无损音视频快速剪辑抽帧 | FFmpeg 硬件编码与 macOS 适配 |
