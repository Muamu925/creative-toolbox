# Creative Toolbox v2 · Illustrator 原生插件核心（CTTextRecovery.aip）

本目录承接 Creative Toolbox v2 的 **自研跨平台 Illustrator 原生 `.aip` 转曲文字恢复插件**，与主桌面壳及 Rust `core-fonts` 字体架通过共享字形索引文件无缝联动。

完整设计规划、竞品对标分析与验收矩阵见：[ILLUSTRATOR_TEXT_RECOVERY_DESIGN.md](../../docs/ILLUSTRATOR_TEXT_RECOVERY_DESIGN.md)。

## 架构分层（5 个核心 C++17 模块）

1. **`VectorGlyphRasterizer` & `OutlineClusterer`（`Sources/VectorGlyphRasterizer.{hpp,cpp}`）**
   - 直接从矢量三次贝塞尔轮廓进行扫描线偶奇填充栅格化，无画布缩放 DPI 损失，原生处理镂空字形（如 `O`、`口`、`回`）；
   - 通过 Union-Find 迭代聚类将汉字多偏旁/多笔画（如 `三`、`林`）与带点字母合并为单字单元，支持横排（LTR）与竖排（RTL）阅读顺序。
2. **`GlyphMatchScorer v2`（`Sources/GlyphMatchScorer.{hpp,cpp}`）**
   - 五维字形指纹融合打分（IoU `0.42` + 行列投影余弦 `0.24` + 1px 轮廓倒角 `0.16` + 宽高比 `0.10` + 笔画密度 `0.08`）；
   - 输出 `High / Medium / Low` 置信度与 `ambiguous_top2` 易混字符歧义标记，透传 `requires_temp_activation`。
3. **`TextMergeEngine v2`（`Sources/TextMergeEngine.{hpp,cpp}`）**
   - 支持横排（`HorizontalLTR`）与竖排中文（`VerticalRTL`）智能聚类与段落合并，结合旋转角度阈值隔离非平行文本，完整保留多段样式映射。
4. **`FontShelfBridge`（`Sources/FontShelfBridge.{hpp,cpp}`）**
   - 零外部依赖解析 Rust `core-fonts` 导出的 `<data_dir>/bridges/font-glyph-index.json`，生成包含未安装本地字体临时激活请求的 `RecoveryPlan` JSON。
5. **`HostContracts` & `RecoveryOrchestrator`（`Sources/HostContracts.hpp`, `Sources/HostPluginEntry.cpp`）**
   - 通过 `IHostDocumentAdapter` 抽象解耦 Adobe Illustrator 2026 SDK 套件调用（`#ifdef CT_AIP_WITH_SDK`）；
   - 强制在单次 `AIUndoSuite` 事务中先将原始转曲轮廓备份至隐藏图层 `CT_Outlines_Backup`，若备份失败立即中止，确保原稿零破坏。

## 快速运行与验收

```bash
# 1. C++17 严格编译 (-Wall -Wextra -Werror) + ASan/UBSan 全量测试（离线可执行）
python3 v2/native-extensions/illustrator-aip/scripts/build_and_test.py --sanitize

# 2. 构建原生 macOS arm64 CTTextRecovery.aip 插件包（输出至 build/products/CTTextRecovery.aip）
python3 v2/native-extensions/illustrator-aip/scripts/build_and_test.py --sanitize --build-aip

# 3. 可选：使用本机 Xcode 在隔离目录探测构建官方 MenuPlay 基线（不污染 .runtime/）
python3 v2/native-extensions/illustrator-aip/scripts/build_and_test.py --sanitize --probe-official-sample
```
