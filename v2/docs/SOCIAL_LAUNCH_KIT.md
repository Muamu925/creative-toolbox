# 创作工具箱 v2 · 社交媒体宣发与产品宣传片发布套件

本套件配套 [v2/promo](../promo/) 独立代码宣传片工程（45 秒 60fps Apple Liquid Glass 动效，原生支持 **16:9 横屏** 与 **9:16 竖屏** 切换、Web Audio 程序化合成音效与纯净录制模式），帮助你一站式在 **小红书 / 抖音 / B 站 / X / V2EX / 少数派** 发布并吸引设计师用户与开源共创者。

---

## 一、宣传片启动与一键录屏指南

### 1. 启动导演控制台
在仓库 `v2/` 目录运行：

```bash
pnpm promo
```

浏览器打开 `http://localhost:4173` 即可进入交互式导演台：
- **横竖屏秒切**：顶部一键切换 `16:9 横屏 (1920×1080)`（适合 B 站 / YouTube / X）或 `9:16 竖屏 (1080×1920)`（适合小红书 / 抖音 / 视频号）。
- **程序化音效**：点击底部音量图标（快捷键 `M`）开启内置 Web Audio 合成音效（玻璃微震、激光扫频、机械按键、转曲识字提示音与收尾和弦）。
- **两种导出成片方式**：
  1. **最高画质（推荐）**：点击右上角「纯净录屏 (H)」隐藏全部界面并从 `00:00` 自动播放，配合 macOS **QuickTime / CleanShot X / OBS** 以 60fps 录制画面与系统音频。
  2. **浏览器一键导出**：点击右上角「录制 WebM」，选中当前浏览器标签页，系统会自动从 `00:00` 录到 `00:45` 并自动下载 `.webm` 文件。

### 2. 三张黄金封面定格直达链接（直接截图即高清封面）

在 URL 后拼接参数即可精准停在最佳视觉帧并隐藏控制栏：

| 封面主题 | 适用平台 | 直达 URL 参数 | 视觉亮点 |
| --- | --- | --- | --- |
| **封面 A：转曲文字一键还原** | 小红书 / 抖音高点击痛点封面 | `?t=18.55&aspect=9:16&clean=1&paused=1` | 蓝光扫过 Illustrator 锚点路径，瞬间变为可编辑文字 + 96% 字体置信度 |
| **封面 B：液态玻璃主工作台** | B 站 / 少数派 / V2EX 颜值封面 | `?t=10.60&aspect=16:9&clean=1&paused=1` | Apple Liquid Glass 主窗 + 屏幕使用时间图 + 灵动岛悬浮监控胶囊 |
| **封面 C：开源插件生态共创** | 掘金 / GitHub / X 开发者招募 | `?t=36.80&aspect=16:9&clean=1&paused=1` | 深邃终端命令行 + 6 张霓虹插件卡 + 虚线「你的创意插件 PR」召唤卡 |

---

## 二、分平台直接可粘贴宣发文案

### 1. 小红书（9:16 竖屏视频 / 图文）

**备选爆款标题（任选其一）：**
1. 设计师熬夜做完 AI 稿子忘了存？我开源了一个免费全能工作台
2. 文字转曲没留备份别重打了！这个开源免费小工具直接离线还原
3. 用 Apple 液态玻璃重做了一套设计师工具箱｜macOS & Win 开源免费

**正文文案：**
```text
做设计最崩溃的四个瞬间，你中了几个？
① Adobe 突然闪退，3 小时排版直接白干
② 客户要改字，打开源文件发现已经转曲还忘了备份
③ 电脑动不动只剩 2GB，又不敢乱删缓存怕误删工程稿
④ 批量转 WebP / 图转 SVG / 查印前 CMYK 要开五六个网页

所以我干脆用 Rust + Tauri v2 重新写了一套「创作工具箱 v2」，全程免费开源，macOS 和 Windows 都能用：

✨ 真正解决设计师痛点的 5 个硬核功能：
1️⃣ Illustrator 三级证据防崩保存（L0→L3 核验文件真实落盘）
2️⃣ 转曲文字离线一键还原（保留隐藏备份层 + 自动匹配本机字体）
3️⃣ 安全储存清理（白名单预演，只移入废纸篓随时可还原）
4️⃣ ⌘J 常驻桌面 AI 助手 + 离线批量转 WebP / VTracer 图转 SVG
5️⃣ 极简开放插件生态：5 分钟就能写一个属于自己的效率插件

软件完全开源免费（MIT 协议），无广告无强制订阅，内置双源自动在线更新。
开源地址放评论区置顶啦，也超级欢迎懂设计或会写代码的朋友一起共创插件！
```

**置顶评论模板：**
```text
开源仓库 & 最新安装包下载：
GitHub 搜索：Muamu925/creative-toolbox（点个 Star 防走丢！）
如果国内直连 GitHub 较慢，应用内已自带双源在线更新通道，也可以直接私信/看主页置顶获取镜像安装包。欢迎在 Issues 许愿下一个想做的设计师小插件！
```

**推荐话题标签：**
`#平面设计师必备` `#Illustrator技巧` `#独立开发` `#开源软件推荐` `#macOS效率工具` `#设计神器` `#Windows必备软件` `#AI工具`

---

### 2. 抖音 / 微信视频号（9:16 竖屏快节奏口播 / 纯音画版）

**标题：**
`写给设计师的开源免费效率工作台！AI 防崩保存 + 转曲一键还原 + 离线批处理，macOS & Win 双端开源`

**45 秒字幕卡点脚本（与代码动画严丝合缝）：**
- `00:00 – 00:06`：闪退、转曲、磁盘爆红、切十个工具……受够了？
- `00:06 – 00:13`：全新「创作工具箱 v2」，Apple 液态玻璃原生桌面工作台。
- `00:13 – 00:17`：Illustrator 每一次自动保存，都经过 L0 到 L3 三级落盘核验。
- `00:17 – 00:21`：文字转曲没备份？纯离线一键扫描还原，原填色与备份层自动保留。
- `00:21 – 00:25`：清理 24GB 创意缓存只进废纸篓可还原，屏幕取色直出印刷 CMYK。
- `00:25 – 00:31`：按下 ⌘J 随时呼出桌面 AI 助手，离线批量转 WebP 与 SVG 矢量化 0.8 秒搞定。
- `00:31 – 00:39`：MIT 开源免费，一条命令 5 分钟写个新插件，欢迎设计师和开发者一起共创。
- `00:39 – 00:45`：GitHub 搜索 `Muamu925/creative-toolbox`，免费下载，点亮 Star！

---

### 3. B 站（16:9 横屏 1080P60 发布片）

**标题：**
`【开源免费】我用 Rust + Tauri v2 给设计师做了一套苹果液态玻璃效率工作台（AI防崩/转曲还原/离线批处理/跨平台）`

**简介 & 进度条章节：**
```text
一款完全开源免费（MIT）的跨平台设计师桌面插件工作台 —— 创作工具箱 v2 正式发布！
从零基于 Rust + Tauri v2 + React 19 + Illustrator 2026 原生插件架构重构，原生支持 macOS Apple Silicon 与 Windows x64。

📦 GitHub 开源仓库 & 下载：https://github.com/Muamu925/creative-toolbox
⚡ 应用内置双源自动更新（GitHub Releases 优先，自动回退官方镜像通道）

🎬 影片章节：
00:00 设计师日常的 5 个崩溃瞬间
00:06 Liquid Glass 主工作台与悬浮监控胶囊
00:13 Illustrator 三级证据防崩自动保存
00:17 高能演示：转曲矢量文字离线一键还原
00:21 废纸篓级安全缓存清理 & CMYK 印前取色
00:25 ⌘J 桌面常驻 AI 助手 + 离线 WebP / SVG 批处理
00:31 5 分钟创建社区插件 · 招募共创者
00:39 开源地址与下载方式

🤝 欢迎共创：
无论是设计师提需求 / 贡献审美建议，还是前端 / Rust / C++ 开发者提 PR 贡献插件，都非常欢迎来 GitHub 一起玩！觉得有帮助请一键三连支持一下开源项目～
```

---

### 4. X / Twitter（中英双语发布帖）

```text
Introducing Creative Toolbox v2 — an open-source, cross-platform desktop workbench built for designers & makers. ✨

Built with Rust + Tauri v2 + React 19 + native Illustrator 2026 C++ plugin:
• L0–L3 verified Illustrator autosave protection
• Offline outlined-vector → editable text recovery
• Safe Trash-only creative cache cleanup & CMYK color tools
• ⌘J floating AI assistant (BYOK / Ollama) + local WebP & VTracer SVG batch tools
• 5-minute open plugin SDK (macOS & Windows)

100% free & MIT open source. Stars & plugin PRs welcome! 🚀
👉 https://github.com/Muamu925/creative-toolbox

#OpenSource #DesignTools #RustLang #Tauri #BuildInPublic
```

---

### 5. V2EX / 少数派 / 掘金 深度发布帖模板

**标题：**
`[开源自荐] 创作工具箱 v2：基于 Rust + Tauri v2 的跨平台设计师效率工作台，内置 AI 助手、Illustrator 原生防崩/转曲还原与开放插件系统`

**核心段落结构：**
1. **为什么要做 v2**：从早期个人脚本演进为完整桌面工作台，用 Rust 多 crate 工作区 + Tauri v2 + React 19 彻底重构，把启动体积、磁盘安全边界和跨平台（macOS + Windows）能力做到生产级。
2. **三个最花心思的工程细节**：
   - **安全清理零误删**：先整批预检与去重、拒绝符号链接逃逸，原生调用系统废纸篓 API 保留完整可还原路径。
   - **Illustrator 原生 C++ 插件**：基于 Illustrator 2026 SDK 编译 arm64 原生 `.aip`，把自动保存拆为 L0–L3 证据链，离线 Vision + CoreText 将已转曲文字安全还原为可编辑文本框并保留隐藏备份层。
   - **双源自动在线更新**：支持 SHA-256 严格验签与回滚，优先拉取 GitHub Releases，弱网环境无缝回退至镜像更新源。
3. **邀请共创**：仓库内置插件脚手架 `node scripts/create-ct-plugin.mjs`，5 分钟即可产出标准 `ct-plugin.json` 并接入工作台。附上 GitHub 仓库链接与宣传片视频。
