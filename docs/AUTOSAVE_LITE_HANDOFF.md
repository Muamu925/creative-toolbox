# 轻量自动保存开发交接

更新于 2026-12-01。接手后可先运行 Windows 便携包，确认规则和界面，再从 GitHub 重建开发环境。日常使用见[轻量版说明](AUTOSAVE_LITE.md)。

## 本次交付

- 独立的 Windows x64 轻量版。纯白主窗口、石墨色主按钮，磨砂图形随观察、自动与暂停状态变色。主窗口可以编辑和导入导出应用规则、查看活动记录及切换后台。
- GitHub 交接分支 `codex/autosave-lite-handoff` 以主分支 0.10.1 为基线。此分支的 Windows 轻量版和完整版共用规则判定、系统适配及自动发送互斥，两者每次启动均进入观察模式。
- 原生 Mac 菜单栏版本在独立的 [macOS Lite 分支](https://github.com/Muamu925/creative-toolbox/tree/codex/autosave-lite) 继续维护。原生版的选应用、权限和恢复资料说明以该分支为准。
- Windows 交接文件为 `CreativeAutosaveLite-Windows-x64.zip`、`CreativeAutosaveLite-source.zip` 和 `CreativeAutosaveLite-SHA256.txt`。开发机存放在项目的 `artifacts/2026-12-01-github-handoff/`。也可用下方命令重新生成。

## 换电脑

1. 旧电脑打开轻量版，通过「更多 → 导出规则」导出 JSON。需要保留本地日志时，另外从 `%LOCALAPPDATA%\CreativeToolboxLite` 复制 `events.jsonl` 以及存在的 `events.previous.jsonl`。
2. 在新电脑解压整个便携包，保留 `CreativeAutosave.exe` 和同层的 `_internal`。已取得 SHA-256 校验文件时，可用 `Get-FileHash -Algorithm SHA256` 核对压缩包。
3. 启动应用，通过「更多 → 导入规则」恢复 JSON，确认程序位置、间隔、空闲时间和保存快捷键。更换安装目录后应更新规则指向的程序路径。先在观察模式下用临时文档检查。
4. 如果还要迁移完整版资料，在旧电脑从「资源库 → 完整备份」导出 `.ctbackup`，在新电脑的对应完整版恢复。完整版资料、轻量版规则和开发源码分别迁移。

## 新机开发

在带 Tk 的 64 位 Python 3.12 或更新版本的 Windows 环境执行以下命令。从轻量源码包继续时，直接从创建虚拟环境的命令开始。

```powershell
git clone --branch codex/autosave-lite-handoff https://github.com/Muamu925/creative-toolbox.git
cd creative-toolbox
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe run_lite.py --data-dir .runtime/lite-dev
.\.venv\Scripts\python.exe -m unittest tests.test_autosave_lite tests.test_safety -v
.\.venv\Scripts\python.exe -m pip install -r requirements-build.txt
.\.venv\Scripts\python.exe tools/package_lite_windows.py --output artifacts/2026-12-01-github-handoff
```

从整个仓库测试完整版时，另安装 `requirements.txt`，再运行 `python -m unittest discover -q`。旧机器的 `.venv` 由本机 Python 路径创建，换机时请重建。用独立的 `--data-dir` 开发可将测试规则与日常规则隔开。

| 路径 | 维护内容 |
| --- | --- |
| `run_lite.py`、`creative_toolbox/lite.py` | 启动入口、规则界面、观察与后台操作 |
| `creative_toolbox/lite_style.py`、`lite_tray.py` | 界面令牌、绘制的状态图形、Windows 通知区域 |
| `creative_toolbox/core.py`、`controller.py`、`platforms/` | 规则判定、发送控制、系统适配 |
| `creative_toolbox/storage.py`、`session_lock.py` | 规则校验、原子写入、运行与自动发送互斥 |
| `tests/test_autosave_lite.py`、`tests/test_safety.py` | 规则迁移、窗口、互斥及发送保护回归 |
| `tools/package_lite_windows.py`、`tools/check_lite_windows.py` | 便携打包、ZIP 校验和 Windows 临时文档验收 |

## 验收状态

纯白界面已在 Windows 100% 和 150% 缩放下检查。便携包构建会验证 ZIP 完整性与解压后的独立启动，源码包会从解压副本运行轻量和保存保护专项测试。历史持续测试对模拟编辑器运行 4 小时 55 分钟，完成 35,374 次检查。

**实际写盘仍待验收。** Windows 系统接受过临时编辑器的 `Ctrl+S` 请求，两种隔离编辑器均未收到对应按键或写入验收文件。程序会把这类事件记录为「已发送保存请求 · 结果未确认」。复测时仅用可丢弃文档，检查实际文件内容及修改时间。macOS 真机上的轻量界面、权限和宿主保存也仍待验证。

```powershell
.\.venv\Scripts\python.exe tools/check_lite_windows.py --focus-seconds 60 --output artifacts/lite-native.json
```
