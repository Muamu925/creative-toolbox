"""Send one real Ctrl+S exclusively to our temporary test process, never user apps."""
from __future__ import annotations

import os
import subprocess
import sys
import time
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))


def receiver(marker: Path, timeout=18):
    import ctypes as C
    from ctypes import wintypes as W
    import tkinter as tk
    from tkinter import ttk

    window = tk.Tk()
    window.title("Creative Toolbox — isolated save test")
    window.geometry("475x150")
    window.attributes("-topmost", True)
    container = ttk.Frame(window, padding=15)
    container.pack(fill="both", expand=True)
    ttk.Label(container, text="Click the temporary draft, then wait for the save test.").pack(anchor="w")
    editor = ttk.Entry(container)
    editor.insert(0, "Temporary draft — Ctrl+S writes only the test document")
    editor.pack(fill="x", pady=10)

    def on_key(event):
        if event.keysym in ("Control_L", "Control_R", "s", "S"):
            with marker.with_suffix(".events.txt").open("a", encoding="utf-8") as stream:
                stream.write(f"Tk keypress: {event.keysym}, modifier state {event.state:#x}\n")
        if event.keysym.casefold() != "s" or not event.state & 0x0004:
            return
        marker.write_text("SAVED: temporary test document\n", encoding="utf-8")
        window.after(300, window.quit)
        return "break"

    editor.bind("<KeyPress>", on_key)
    window.update_idletasks()
    user = C.WinDLL("user32")
    user.GetAncestor.argtypes, user.GetAncestor.restype = [W.HWND, W.UINT], W.HWND
    user.SetForegroundWindow.argtypes, user.SetForegroundWindow.restype = [W.HWND], W.BOOL
    hwnd = user.GetAncestor(window.winfo_id(), 2)
    marker.with_suffix(".ready.json").write_text(json.dumps({"pid": os.getpid(), "window": hwnd}), encoding="utf-8")
    # Foreground request is limited to our test window, never a user's editor.
    def activate():
        user.SetForegroundWindow(hwnd)
        editor.focus_set()

    window.after(200, activate)
    window.after(timeout * 1000, window.quit)
    window.mainloop()
    window.destroy()
    return 0


def main():
    if len(sys.argv) in (3, 4) and sys.argv[1] == "--receiver":
        return receiver(Path(sys.argv[2]), int(sys.argv[3]) if len(sys.argv) == 4 else 18)
    if sys.platform != "win32":
        print("Windows-only native integration check")
        return 2
    from creative_toolbox.core import Shortcut
    from creative_toolbox.platforms.windows import WindowsBackend
    folder = ROOT / ".runtime" / "native-smoke"
    folder.mkdir(parents=True, exist_ok=True)
    marker = folder / "saved-test-document.txt"
    marker.unlink(missing_ok=True)
    ready = marker.with_suffix(".ready.json")
    ready.unlink(missing_ok=True)
    marker.with_suffix(".events.txt").unlink(missing_ok=True)
    process = subprocess.Popen([sys.executable, str(Path(__file__).resolve()), "--receiver", str(marker)],
                               creationflags=subprocess.CREATE_NO_WINDOW)
    backend = WindowsBackend()
    deadline = time.monotonic() + 16
    stable_since, target_key = None, None
    last_reason = "receiver not ready"
    try:
        while time.monotonic() < deadline:
            snap = backend.capture()
            receiver_pid = json.loads(ready.read_text(encoding="utf-8"))["pid"] if ready.exists() else None
            last_reason = f"receiver={receiver_pid}, foreground={snap.target.pid if snap.target else None}, blocked={snap.blocked}, pressed={snap.pressed}, idle={snap.idle:.1f}"
            if snap.target and snap.target.pid == receiver_pid:
                if snap.target.key != target_key:
                    stable_since, target_key = time.monotonic(), snap.target.key
                if not snap.pressed and not snap.blocked and snap.idle >= 2 and time.monotonic() - stable_since >= 1:
                    ok, message = backend.send(snap, Shortcut.parse("Ctrl+S"), 2)
                    print(f"Native dispatch to isolated receiver: {ok}; {message}", flush=True)
                    time.sleep(0.2)
                    after = backend.capture()
                    print(f"After dispatch: receiver={receiver_pid}, foreground={after.target.pid if after.target else None}, input_changed={after.input_token != snap.input_token}", flush=True)
                    if not ok:
                        return 1
                    for _ in range(20):
                        if marker.exists():
                            print("PASS: receiver handled Ctrl+S and wrote the temporary document", flush=True)
                            return 0
                        time.sleep(0.1)
                    print("FAIL: no receiver acknowledgment", flush=True)
                    return 1
            else:
                stable_since, target_key = None, None
            time.sleep(0.2)
        print("BLOCKED: receiver never became an idle, eligible foreground window; no keys sent. " + last_reason, flush=True)
        return 2
    finally:
        if process.poll() is None:
            process.terminate()
        process.wait(timeout=5)


if __name__ == "__main__":
    raise SystemExit(main())
