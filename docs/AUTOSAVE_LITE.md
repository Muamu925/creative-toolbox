# 轻量版自动保存

轻量版将应用规则、观察状态与暂停控制集中在一个独立窗口。Windows 便携包解压后运行 `CreativeAutosave.exe`，首次启动进入观察模式。请保留可执行文件旁的 `_internal` 文件夹。

11 月 24 日的界面版采用纯白窗口底色和石墨色主按钮，状态卡右侧的磨砂玻璃图形随保存状态改变颜色。上方状态卡集中显示当前模式、前台应用和保存条件。规则列表、启用操作和活动记录可从主窗口直接访问，窄窗口中的规则列表可以滚动。

## 使用

1. 首次使用时，先在目标软件内手动保存文档，确认保存快捷键。
2. 在「应用规则」选择预设并启用，或通过「添加应用」选择程序文件、最短保存间隔和输入空闲时间。只想在到点时收到提示，可以勾选「仅提醒手动保存」。
3. 保持观察模式，切回目标软件并让输入自然停顿。回到轻量版，点击右上角「活动记录」确认该应用是否满足条件。
4. 点击「开启自动保存」并确认。工作时可以点击「后台运行」，从 Windows 通知区域打开、暂停或退出。托盘不可用时会最小化到任务栏。

最短间隔从工具箱观察到该窗口起算。自动模式在应用匹配、窗口稳定、达到空闲和间隔条件时发送保存快捷键。日志记录发送请求及系统拦截情况，文件是否已保存可在宿主软件确认。窗口切换、锁屏、部分输入控件、持键、拖拽和输入法组词会延后或拦截发送。上次发送失败后，可修正问题，再从「更多 → 重新计时」恢复该应用。

## 换电脑

- 旧电脑从轻量版「更多 → 导出规则」保存 JSON。在新电脑从同菜单导入，确认替换当前规则。
- Windows 默认资料目录为 `%LOCALAPPDATA%\CreativeToolboxLite`。其中 `settings.json` 保存规则，`events.jsonl` 保存本地活动记录。需要保留旧日志时，另外复制日志及存在的上一份轮转文件。
- 程序绝对路径可能在新电脑变化。导入后核对应用路径及快捷键，再从观察模式启动。此开发版本的轻量版与完整版共享自动发送权限，同一用户每次只能开启其中一个的自动发送。
- 从同一开发版本的完整版迁入时，可以导入其数据目录中的 `settings.json`。完整版的 `.ctbackup` 由完整版打开。

## 继续开发

在源码根目录运行。Windows 需要带 Tk 的 Python 3.12 或更高版本，轻量版运行时使用 Python 标准库。

```powershell
python run_lite.py --data-dir .runtime/lite-dev
python -m unittest tests.test_autosave_lite tests.test_safety -v
python -m pip install -r requirements-build.txt
python tools/package_lite_windows.py --output artifacts/2026-12-01-github-handoff
```

打包脚本生成 Windows x64 便携包、单独的轻量源码包和 SHA-256 文件，并分别检查解压启动和解压后的源码测试。轻量源码包携带下表所需代码与测试，换机时仍需另外导出个人规则。

| 位置 | 用途 |
| --- | --- |
| `run_lite.py` | 源码与打包启动入口 |
| `creative_toolbox/lite.py`、`lite_style.py`、`lite_tray.py` | 轻量窗口、规则编辑、界面样式和 Windows 通知区域 |
| `creative_toolbox/core.py`、`controller.py`、`platforms/` | 两版共用的规则判定、发送逻辑和系统适配 |
| `creative_toolbox/storage.py`、`session_lock.py` | 规则持久化、进程互斥及自动发送权限 |
| `tests/test_autosave_lite.py`、`tools/check_lite_windows.py` | 可重复的规则、窗口、互斥与隔离的 Windows 临时文档检查 |

主动运行真实快捷键检查时，点击测试编辑框并保持输入空闲约 12 秒。该检查使用 Tk 临时编辑器，仅允许此次创建的进程及窗口接收保存请求。

```powershell
python tools/check_lite_windows.py --focus-seconds 60 --output artifacts/lite-native.json
```
