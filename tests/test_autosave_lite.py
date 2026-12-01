from dataclasses import replace
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

from creative_toolbox.controller import Controller
from creative_toolbox.session_lock import SessionLock
from creative_toolbox.storage import Settings, Store, read_settings, write_settings
from tests.test_safety import FakeBackend, profile


class SessionLockTests(unittest.TestCase):
    def test_two_frontends_share_one_active_sender(self):
        with tempfile.TemporaryDirectory() as directory:
            guard = Path(directory) / "autosave.guard"
            settings = Settings([profile()])
            full = Controller(FakeBackend(), settings, send_lock=SessionLock(guard))
            lite = Controller(FakeBackend(), settings, send_lock=SessionLock(guard))
            try:
                full.arm()
                with self.assertRaisesRegex(ValueError, "另一个工具箱"):
                    lite.arm()
                self.assertFalse(lite.automatic)
                full.disarm()
                lite.arm()
                self.assertTrue(lite.automatic)
            finally:
                full.disarm()
                lite.disarm()

    def test_cross_process_lock_is_released_on_abrupt_exit(self):
        with tempfile.TemporaryDirectory() as directory:
            guard = Path(directory) / "autosave.guard"
            parent = SessionLock(guard)
            child_code = (
                "import os, sys; from creative_toolbox.session_lock import SessionLock; "
                "lock = SessionLock(sys.argv[1]); os._exit(0 if lock.acquire() else 7)"
            )
            args = [sys.executable, "-c", child_code, str(guard)]
            try:
                self.assertTrue(parent.acquire())
                self.assertEqual(subprocess.run(args, timeout=6).returncode, 7)
                parent.release()
                self.assertEqual(subprocess.run(args, timeout=6).returncode, 0)
                self.assertTrue(parent.acquire())
            finally:
                parent.release()

    def test_settings_round_trip_and_failed_write_preserves_rules(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "settings.json"
            settings = Settings([profile(reminder_only=True), profile(id="mac", platform="darwin")])
            write_settings(path, settings, "win32")
            self.assertEqual(read_settings(path, "win32"), settings)
            with patch("creative_toolbox.storage.os.replace", side_effect=OSError("disk error")):
                with self.assertRaises(OSError):
                    write_settings(path, Settings([]), "win32")
            with self.assertRaises(ValueError):
                write_settings(path, Settings([profile(interval=True)]), "win32")
            self.assertEqual(read_settings(path, "win32"), settings)
            self.assertEqual(list(path.parent.iterdir()), [path])


class FileEditor(FakeBackend):
    """Simulate the native adapter while writing an actual disposable document."""

    def __init__(self, document):
        super().__init__()
        self.document = document

    def send(self, expected, shortcut, idle_required):
        result = super().send(expected, shortcut, idle_required)
        self.document.write_text("edited draft", encoding="utf-8")
        return result


class LiteWindowTests(unittest.TestCase):
    def setUp(self):
        try:
            import tkinter
            from creative_toolbox.lite import LiteWindow
            root = tkinter.Tk()
        except ImportError as exc:
            self.skipTest(f"Tk unavailable: {exc}")
        except tkinter.TclError as exc:
            self.skipTest(f"Desktop unavailable: {exc}")
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        root.withdraw()
        self.folder = Path(temporary.name)
        self.document = self.folder / "test-document.txt"
        self.store = Store(self.folder / "lite", "win32")
        self.store.save(Settings([profile()]))
        self.backend = FileEditor(self.document)
        self.guard = self.folder / "autosave.guard"
        self.window = LiteWindow(root, self.backend, self.store, SessionLock(self.guard), start_timer=False)
        self.addCleanup(self.window.quit)
        root.update_idletasks()

    def advance(self, first, last):
        for tick in range(first * 2, last * 2 + 1):
            self.window.controller.tick(tick / 2)

    def arm(self):
        with patch("creative_toolbox.lite.messagebox.askyesno", return_value=True):
            self.window.arm_button.invoke()
        self.assertTrue(self.window.controller.automatic)

    def test_controls_observe_pause_send_once_and_remind(self):
        self.assertEqual(self.window.mode.cget("text"), "观察模式")
        self.advance(0, 12)
        self.assertFalse(self.document.exists())
        self.assertEqual(self.window.controller.observations, 1)
        self.arm()
        self.window.pause_button.invoke()
        self.advance(13, 27)
        self.assertFalse(self.document.exists())
        self.window.pause_button.invoke()
        self.advance(28, 52)
        self.assertEqual(self.document.read_text(encoding="utf-8"), "edited draft")
        self.assertEqual([shortcut.text() for shortcut in self.backend.sent], ["Ctrl+S"])
        self.assertEqual(self.window.controller.requests, 1)
        self.assertTrue(self.window.commit(Settings([profile(reminder_only=True)])))
        self.assertFalse(self.window.controller.automatic)
        self.arm()
        self.advance(53, 68)
        self.assertEqual(len(self.backend.sent), 1)
        self.assertIn("此应用仅提醒", self.window.recent_events[-1])

    def test_rule_edit_suspends_automatic_and_is_restored_from_disk(self):
        self.arm()
        self.window.pause_button.invoke()
        self.window.enable_button.invoke()
        self.assertEqual(self.window.mode.cget("text"), "观察模式")
        self.assertFalse(self.window.controller.automatic)
        self.assertFalse(Store(self.store.root, "win32").load().profiles[0].enabled)
        other = SessionLock(self.guard)
        try:
            self.assertTrue(other.acquire())
        finally:
            other.release()

    def test_invalid_import_keeps_current_state_and_valid_import_replaces_it(self):
        self.arm()
        config = self.folder / "import.json"
        config.write_text("{", encoding="utf-8")
        with patch("creative_toolbox.lite.filedialog.askopenfilename", return_value=str(config)):
            with patch("creative_toolbox.lite.messagebox.showerror") as error:
                self.window.import_rules()
                error.assert_called_once()
            self.assertTrue(self.window.controller.automatic)
            self.assertEqual(self.store.load().profiles, [profile()])
            candidate = Settings([replace(profile(), interval=300)])
            write_settings(config, candidate, "win32")
            with patch("creative_toolbox.lite.messagebox.askyesno", return_value=True):
                self.window.import_rules()
        self.assertEqual(self.store.load(), candidate)
        self.assertFalse(self.window.controller.automatic)

    def test_compact_window_keeps_status_rule_actions_and_log_visible(self):
        root = self.window.root
        root.geometry("%dx%d" % root.minsize())
        root.deiconify()
        root.update()
        for control in (self.window.arm_button, self.window.more, self.window.rules,
                        self.window.edit_button, self.window.enable_button, self.window.summary):
            with self.subTest(control=control):
                self.assertTrue(control.winfo_ismapped())
                right = control.winfo_rootx() - root.winfo_rootx() + control.winfo_width()
                bottom = control.winfo_rooty() - root.winfo_rooty() + control.winfo_height()
                self.assertLessEqual(right, root.winfo_width())
                self.assertLessEqual(bottom, root.winfo_height())
        self.assertGreaterEqual(self.window.rules.winfo_height(), self.window.appearance.px(65))

    def test_edit_dialog_persists_values_through_its_save_action(self):
        from creative_toolbox.lite import RuleDialog

        root = self.window.root
        root.deiconify()
        root.update()

        def edit():
            dialog = next(widget for widget in root.winfo_children() if isinstance(widget, RuleDialog))
            dialog.name.set("测试编辑器")
            dialog.interval.set("300")
            dialog.ok()

        # Close the test dialog even if its validation unexpectedly prevents saving.
        def cancel():
            for widget in root.winfo_children():
                if isinstance(widget, RuleDialog):
                    widget.cancel()

        edit_timer = root.after(100, edit)
        cancel_timer = root.after(2000, cancel)
        try:
            self.window.edit_button.invoke()
        finally:
            root.after_cancel(edit_timer)
            root.after_cancel(cancel_timer)
        rule = self.store.load().profiles[0]
        self.assertEqual((rule.name, rule.interval), ("测试编辑器", 300))

    @unittest.skipUnless(sys.platform == "win32", "Windows notification area")
    def test_windows_background_and_restore_keep_current_mode(self):
        from creative_toolbox.lite_tray import LiteTray

        self.window.root.deiconify()
        self.window.root.update_idletasks()
        self.window.tray = LiteTray(self.window)
        self.assertTrue(self.window.tray.hwnd)
        self.arm()
        self.window.background()
        self.window.root.update_idletasks()
        expected = "withdrawn" if self.window.tray.visible else "iconic"
        self.assertEqual(self.window.root.state(), expected)
        self.window.restore()
        self.window.root.update_idletasks()
        self.assertEqual(self.window.root.state(), "normal")
        self.assertTrue(self.window.controller.automatic)
