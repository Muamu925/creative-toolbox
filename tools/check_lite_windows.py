"""End-to-end Windows check of the Lite timer, arm control and a disposable document."""
import argparse
from dataclasses import replace
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import monotonic
import tkinter as tk
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
from creative_toolbox.core import Profile
from creative_toolbox.lite import LiteWindow
from creative_toolbox.platforms.windows import WindowsBackend
from creative_toolbox.session_lock import SessionLock
from creative_toolbox.storage import Settings, Store


class ReceiverOnly:
    platform = "win32"

    def __init__(self, ready):
        self.native = WindowsBackend()
        self.ready = ready
        self.pid = None
        self.handle = None
        self.seen = set()

    def capture(self):
        snap = self.native.capture()
        if not self.pid and self.ready.exists():
            try:
                receiver = json.loads(self.ready.read_text(encoding="utf-8"))
                self.pid, self.handle = receiver["pid"], str(receiver["window"])
            except ValueError:
                pass
        if self.pid:
            if snap.target is None:
                self.seen.add(snap.blocked or "no foreground")
            elif snap.target.pid == self.pid:
                self.seen.add("receiver, correct window" if snap.target.window == self.handle else "receiver, other window")
            else:
                self.seen.add("another foreground process")
        if snap.target and snap.target.pid == self.pid and snap.target.window == self.handle:
            return snap
        return replace(snap, target=None, can_send=False)

    def send(self, expected, shortcut, idle):
        if not expected.target or (expected.target.pid, expected.target.window) != (self.pid, self.handle):
            raise AssertionError("Only this test's receiver may be addressed")
        return self.native.send(expected, shortcut, idle)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--focus-seconds", type=int, default=22)
    args = parser.parse_args()
    with TemporaryDirectory() as directory:
        folder = Path(directory)
        marker = folder / "temporary-editor.txt"
        backend = ReceiverOnly(marker.with_suffix(".ready.json"))
        store = Store(folder / "lite", "win32")
        store.save(Settings([Profile("disposable", "Temporary editor", "python.exe", "win32", interval=10, idle=2)]))
        root = tk.Tk()
        root.withdraw()
        window = LiteWindow(root, backend, store, SessionLock(folder / "guard"))
        assert not window.controller.automatic
        with patch("creative_toolbox.lite.messagebox.askyesno", return_value=True):
            window.arm_button.invoke()
        assert window.controller.automatic
        process = subprocess.Popen([sys.executable, str(ROOT / "tools/windows_smoke.py"), "--receiver", str(marker),
                                    str(args.focus_seconds + 2)],
                                   creationflags=subprocess.CREATE_NO_WINDOW)
        start = monotonic()
        statuses = set()

        def check():
            statuses.add(window.detail.cget("text"))
            if marker.exists() or monotonic() - start > args.focus_seconds:
                window.quit()
            else:
                root.after(100, check)

        root.after(100, check)
        try:
            root.mainloop()
        finally:
            if process.poll() is None:
                process.terminate()
            process.wait(timeout=5)
        event_path = marker.with_suffix(".events.txt")
        report = dict(actual_requests=window.controller.requests, elapsed_seconds=round(monotonic() - start, 2),
                      temporary_document=marker.read_text(encoding="utf-8").strip() if marker.exists() else None,
                      receiver_seen=backend.pid is not None, native_focus=sorted(backend.seen), observed_states=sorted(statuses),
                      receiver_events=event_path.read_text(encoding="utf-8").splitlines() if event_path.exists() else [])
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
        print(json.dumps(report))
        return 0 if report["actual_requests"] == 1 and report["temporary_document"] == "SAVED: temporary test document" else 1


if __name__ == "__main__":
    raise SystemExit(main())
