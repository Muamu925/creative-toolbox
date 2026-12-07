# Illustrator 原生扩展（Phase 4 核心）验证记录

记录时间：2026-12-07 13:01

- C++17 核心单测（`-O2 -Wall -Wextra -Werror`）：**通过**（PASS: all illustrator-aip C++17 unit tests succeeded (7 suites)）
- ASan + UBSan 回归：**通过**（PASS: all illustrator-aip C++17 unit tests succeeded (7 suites)）
- 原生 `CTTextRecovery.aip` 构建：**成功**（产物：`build/products/CTTextRecovery.aip`，导出符号：`_PluginMain`，PiPL + Carbon `.rsrc`：已生成（286 bytes），签名：Ad-hoc，`v2/native-extensions/illustrator-aip/build/products/CTTextRecovery.aip/Contents/MacOS/CTTextRecovery: Mach-O 64-bit bundle arm64`）

说明：所有测试均在隔离构建目录内完成，未修改 `.runtime/illustrator-sdk-2026/`，未向本机 Illustrator 插件目录写入任何文件。
