from __future__ import annotations

import argparse
import sys
from pathlib import Path


def main() -> int:
    parser = argparse.ArgumentParser(description="Creative Toolbox")
    parser.add_argument("--data-dir", type=Path)
    parser.add_argument("--screenshot", type=Path, help="Capture this app's own UI, then exit; always observation mode")
    parser.add_argument("--quit-after", type=int, help="Exit after N seconds (smoke testing)")
    parser.add_argument("--safe-mode", action="store_true", help="Open local tools without system input monitoring")
    args = parser.parse_args()
    from PySide6.QtCore import QLockFile, QTimer
    from PySide6.QtGui import QFont, QFontDatabase
    from PySide6.QtWidgets import QApplication, QMessageBox
    from .platforms import load_backend
    from .session_lock import SessionLock
    from .storage import Store, data_directory
    from .ui import MainWindow, STYLE, app_icon

    app = QApplication(sys.argv[:1])
    app.setApplicationName("CreativeToolbox")
    app.setApplicationDisplayName("创作工具箱")
    app.setOrganizationName("CreativeToolbox")
    app.setQuitOnLastWindowClosed(False)
    font = QFontDatabase.systemFont(QFontDatabase.SystemFont.GeneralFont) if sys.platform == "darwin" else QFont("Microsoft YaHei UI", 10)
    app.setFont(font)
    app.setStyleSheet(STYLE)
    app.setWindowIcon(app_icon())
    from .workspace_backup import resolve_workspace
    launch_root = args.data_dir or data_directory()
    try:
        active_root = resolve_workspace(launch_root)
    except Exception as exc:
        QMessageBox.warning(None, "资料暂未打开", str(exc) + "\n请检查数据目录中的 active-workspace.json；原资料未改动。")
        return 1
    store = Store(active_root, sys.platform)
    store.root.mkdir(parents=True, exist_ok=True)
    lock = QLockFile(str(store.root / "instance.lock"))
    lock.setStaleLockTime(0)
    if not lock.tryLock(100):
        QMessageBox.information(None, "工具箱已在运行", "请从系统托盘或菜单栏打开已有的工具箱。")
        return 0
    if args.screenshot or args.safe_mode:
        from .platforms.unavailable import UnavailableBackend
        backend = UnavailableBackend(sys.platform, "本次以安全预览启动，创作保护未启用。")
    else:
        backend = load_backend()
    window = MainWindow(backend, store, store.load(), send_lock=SessionLock(data_directory() / "autosave.guard"))
    window.launch_root = launch_root
    window.show()
    if args.screenshot:
        def capture():
            args.screenshot.parent.mkdir(parents=True, exist_ok=True)
            window.grab().save(str(args.screenshot))
            window.quit_app()
        QTimer.singleShot(1200, capture)
    if args.quit_after:
        QTimer.singleShot(args.quit_after * 1000, window.quit_app)
    code = app.exec()
    lock.unlock()
    return code


if __name__ == "__main__":
    raise SystemExit(main())
