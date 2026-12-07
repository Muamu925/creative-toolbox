# Illustrator 原生转曲文字恢复插件（CTTextRecovery.aip）· 从构思到验收完整设计方案

> 版本：v1.0 · 日期：2026-12-07  
> 代码位置：[v2/native-extensions/illustrator-aip/](../native-extensions/illustrator-aip/)  
> 联动后端：[v2/crates/core-fonts/](../crates/core-fonts/)

---

## 1. 构思背景与对标重构分析（相对开源参考 `sucvvi/zixing`）

开源项目 **字醒（`sucvvi/zixing`）** 验证了「Illustrator 原生 `.aip` 插件 + 内嵌 Web 面板 + OCR / 字形对照 + 文本框合并」在 Illustrator 2026 上的工程可行性，但在高频商业设计场景下存在 5 项结构性短板。本方案在尊重并借鉴其原生宿主架构思路的基础上，面向 **创作工具箱 v2** 做深度重构：

| 痛点维度 | 字醒（参考基线）的局限 | 创作工具箱原生插件（CTTextRecovery.aip）的重构方案 |
| --- | --- | --- |
| **字体库覆盖** | 仅检索操作系统已安装字体，设计师大量未安装的本地商用字体目录无法参与匹配 | **深度联动 `core-fonts` 本地字体架**：通过共享 `glyph-index.json` 检索「系统字体 + 未安装本地文件夹」，选中候选后按需触发**进程级临时激活**再回写 Illustrator |
| **轮廓提取精度** | 依赖屏幕/光栅化截图再 OCR，小字号、细笔画或低对比色易失真 | **直接读取 `AIPathSuite` 矢量贝塞尔曲线**：在纯 C++17 中通过无损贝塞尔细分与扫描线填充（`VectorGlyphRasterizer`）生成超采样规范位图，彻底摆脱视图缩放与抗锯齿干扰 |
| **中文合体字与标点断碎** | 转曲后左右/上下结构汉字（如「明」「林」「国」）及 `i`/`j` 容易被拆成独立路径导致误识别 | **独立 `OutlineClusterer` 字符聚簇引擎**：结合包围盒重叠、主轴投影投影间隙与笔画尺度比例，自动将偏旁部首与点号归并为完整字符单元，支持横排与竖排阅读序 |
| **字形匹配与易混字风险** | 仅依赖单一 OCR 或粗略重叠度，`0/O`、`1/l` 及近似黑体易静默错配 | **多特征融合打分 + 置信度预警（`GlyphMatchScorer v2`）**：融合 IoU、水平/垂直投影直方图余弦相似度、Chamfer 边界距离、宽高比与笔画密度；当 Top-1 分数偏低或 Top-1/Top-2 差距过小时自动标出 `ambiguous` 供人工一键切换候选 |
| **性能与非破坏性回写** | 选中大量转曲路径时易阻塞 Illustrator 主线程，误还原难以回退 | **主线程轻量采集 + 后台线程匹配 + 原子 Undo 事务**：主线程仅提取路径/样式快照；回写时在单个 `AIUndoSuite` 事务中创建可编辑 `AITextFrame`，并将原始转曲路径移入隐藏备份子图层（支持 `⌘Z` 一步无损回退） |

---

## 2. 端到端系统架构

```
┌──────────────────────────────────────────────────────────────────────┐
│                   Adobe Illustrator 2026 宿主进程                     │
│  ┌────────────────────────────────────────────────────────────────┐  │
│  │               CTTextRecovery.aip (C++17 原生插件)              │  │
│  │  1. HostCollector (AIArt / AIPath / AIPathStyle / AIArtboard)  │  │
│  │     └─ 提取选中路径的贝塞尔段、填充色、旋转角、基准坐标         │  │
│  │  2. OutlineClusterer & VectorGlyphRasterizer (纯 C++17)        │  │
│  │     └─ 合并复合路径与汉字偏旁 → 规范 32×32/64×64 字形位图       │  │
│  │  3. TextContentRecognizer (macOS Vision / WinOCR / 人工覆写)   │  │
│  │  4. GlyphMatchScorer v2 + TextMergeEngine (纯 C++17)           │  │
│  │     └─ 融合结构打分 + 置信度/易混字标注 + 横/竖排文本合并       │  │
│  │  5. HostCommitter (AIFont / AITextFrame / AIUndo / AILayer)    │  │
│  │     └─ 原子 Undo 回写可编辑文本框 + 原轮廓转入隐藏备份层        │  │
│  └──────────────────────────▲──────────────────────────┬──────────┘  │
└─────────────────────────────┼──────────────────────────┼─────────────┘
                              │ 本地共享索引 & 临时激活请求（JSON 协议）
┌─────────────────────────────┴──────────────────────────▼─────────────┐
│                   创作工具箱 v2 桌面端（Tauri 2 + Rust）              │
│  • crates/core-fonts                                                 │
│    - 扫描系统字体 + 用户未安装字体目录（纯 Rust SFNT 解析）           │
│    - 维护商用授权标签与分组（fonts-state.json）                       │
│    - 导出共享字体与字形索引（glyph-index.json）                       │
│    - 平台级临时字体激活（macOS CTFontManager / Windows GDI FR_PRIVATE）│
│  • 前端「设计辅助 → 字体管理 / 转曲还原」面板                         │
└──────────────────────────────────────────────────────────────────────┘
```

---

## 3. 核心算法与数据结构设计

### 3.1 矢量贝塞尔直栅格化与偏旁聚簇（`VectorGlyphRasterizer`）
1. **坐标系归一化**：将 Illustrator 的 Y 轴向上坐标系取反统一为屏幕视觉坐标系（`top < bottom`，`left < right`）。
2. **自适应贝塞尔细分**：对每个 `AIPathSegment` 的三次贝塞尔曲线按平坦度阈值递归细分（深度上限保护，防止恶意退化曲线栈溢出），展开为闭合多边形折线。
3. **扫描线奇偶 / 非零环绕填充**：对多子路径（如 `O`、`口`、`回` 的内外环）按奇偶规则（Even-Odd）光栅化到 8-bit 灰度缓冲，精确保留镂空孔洞。
4. **中文合体字聚簇（`OutlineClusterer`）**：
   - 计算所有轮廓组件的包围盒与中位高度 $H_{\text{med}}$；
   - 按水平/垂直排版方向先聚类到逻辑行/列；
   - 在行内对包围盒水平投影重叠、或相邻水平间距小于 $0.18 \cdot H_{\text{med}}$ 且合并后宽高比不超过 $1.28$ 的窄碎片（如 `氵`+`青`、`亻`+`木`、字母 `i`/`j` 的点与竖）自动归并为同一字符单元。

### 3.2 多特征融合字形打分（`GlyphMatchScorer v2`）
对目标字形与候选字形同时裁切紧致包围盒并等比居中缩放至 $32 \times 32$ 规范网格，计算 5 维特征：
- **网格交并比（IoU）**：权重 `0.42`，衡量主骨架像素重合度；
- **水平/垂直投影轮廓余弦相似度（Projection Cosine）**：权重 `0.24`，对笔画位置分布高度敏感，能有效区分字重差异（Regular vs Bold）与衬线特征；
- **简化边界 Chamfer 相似度（Edge Alignment）**：权重 `0.16`，抑制 1 像素级渲染偏移；
- **原始宽高比一致性（Aspect Ratio）**：权重 `0.10`，区分窄体（Condensed）与宽体（Extended）；
- **前景填充密度一致性（Stroke Density）**：权重 `0.08`，区分细体与粗体。

置信度分级与安全策略：
- `high`：`score >= 0.80` 且 `top1 - top2 >= 0.06`；
- `medium`：`score >= 0.62`；
- `low` / `ambiguous`：低分或 Top-2 差值过小，界面强制高亮提示并展示前 3 个候选字体与可编辑文字校对框。

### 3.3 字体架共享桥接协议（`FontShelfBridge`）
- 索引文件路径：`<app_data_dir>/bridges/font-glyph-index.json`（由 `core-fonts` 原子写入）。
- 字段契约：
  ```json
  {
    "schema_version": 1,
    "generated_at": "2026-12-07T01:30:00Z",
    "fonts": [
      {
        "font_id": "sha256-prefix",
        "family": "Source Han Sans SC",
        "style": "Bold",
        "postscript_name": "SourceHanSansSC-Bold",
        "weight": 700,
        "path": "/Users/.../Fonts/SourceHanSansSC-Bold.otf",
        "source": "local_folder",
        "activated": false,
        "license_tag": "free_commercial"
      }
    ]
  }
  ```
- 当 `.aip` 匹配到 `source == "local_folder"` 且 `activated == false` 的字体时，向工具箱发起临时激活请求，待 `core-fonts` 返回有效激活句柄后再调用 Illustrator `AIFontSuite::FindFont` 绑定真实字体。

### 3.4 文本框合并引擎（`TextMergeEngine v2`）
- 支持 **横排（`HorizontalLTR`）** 与 **竖排（`VerticalRTL`）** 双模式；
- 支持自动检测旋转角聚类，避免不同倾斜角度的文本框被错误拼合；
- 完整维护每个原文本框的 `StyleRun`（字体、字重、字号、填充色）在合并后 UTF-8 字节偏移上的无损映射。

---

## 4. 全流程开发与验收计划（构思 → 设计 → 实现 → 验收）

| 阶段 | 交付物 | 自动化 / 实机验收标准 | 当前状态 |
| --- | --- | --- | --- |
| **M1 · 架构与协议冻结** | 本设计文档 + `FontShelfBridge` JSON 契约 + `core-fonts` 索引导出 | Rust 与 C++ 双方双向解析/序列化测试 100% 通过 | **已完成** |
| **M2 · C++17 核心算法重构** | `VectorGlyphRasterizer`（贝塞尔填充 + 汉字偏旁聚簇）、`GlyphMatchScorer v2`（5 维融合 + 置信度预警）、`TextMergeEngine v2`（横/竖排）、`FontShelfBridge` | `clang++ -std=c++17 -O2 -Wall -Wextra -Werror` 编译零警告；ASan + UBSan 全套单元测试 100% 通过 | **已完成** |
| **M3 · 宿主 SDK 桥接骨架与面板协议** | `HostContracts.hpp` + `HostPluginEntry.cpp`（对齐 Illustrator 2026 SDK `AIArt`/`AIPath`/`AITextFrame`/`AIFont`/`AIUndo`/`AIMenu` 接口）+ 桌面端「设计辅助 → 转曲还原」控制面板 | 独立编译静态验证通过；桌面端实时读取 `.aip` 产物与 `glyph-index.json` 状态 | **已完成** |
| **M4 · Xcode 原生 `.aip` 打包编译** | `CTTextRecovery.aip`（arm64 Mach-O bundle，导出 `_PluginMain`，内含 `plugin.pipl`） | 使用隔离输出目录执行 `xcodebuild`，`file` / `nm -gU` 校验产物完整，不污染 `.runtime/illustrator-sdk-2026/` | **待用户批准沙盒外 Xcode 构建**（已备齐脚本与基线） |
| **M5 · Illustrator 2026 实机验收** | 人工授权将 `.aip` 软链/复制到 Illustrator Plug-ins 目录并运行真机用例 | 见第 5 节实机验收清单（5 项核心场景全部通过） | **待用户清醒后人工授权安装并验收** |

---

## 5. 实机验收清单（M5 · 需用户授权后执行）

1. **宿主安全加载**：启动 Adobe Illustrator 2026，无弹窗报错、无崩溃；菜单「窗口 / 创作工具箱 → 转曲文字还原」与「合并文本框」正常出现。
2. **中英混排转曲还原**：选中已「创建轮廓」的思源黑体 / Helvetica 混排标题，正确聚簇合体汉字与字母，保留原填色、字号估算误差 ≤ 8%，位置偏差 ≤ 1.5 pt。
3. **未安装字体临时激活联动**：选中由本地未安装字体文件夹中某商用字体转曲的文字，工具箱自动定位该未安装字体并完成临时激活，Illustrator 内成功还原为真实可编辑字体；关闭激活后系统字体库保持干净。
4. **易混字与低置信度保护**：对 `0O1l` 及艺术变形字进行测试，低置信度字符清晰高亮并允许人工编辑文本后再提交。
5. **非破坏性回退**：还原完成后按一次 `⌘Z`，可完整撤销回写并恢复原始转曲路径；原轮廓备份图层命名清晰且默认隐藏。

---

## 6. 挂起待用户批准事项（安全边界说明）

在无人值守夜间执行期间，以下两类操作严守安全与权限边界，已留待你确认后一键触发：
1. **调用 `xcodebuild` 生成最终 `CTTextRecovery.aip` 产物**（macOS Xcode 构建需读写系统 `ModuleCache.noindex`，超出默认沙盒权限）；
2. **向 `/Applications/Adobe Illustrator 2026/Plug-ins.localized/` 部署 `.aip` 文件**（需显式授权与管理员/应用目录写入权限）。
