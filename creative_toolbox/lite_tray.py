"""Windows notification-area icon driven by Tk's existing Windows message loop."""
import ctypes as C
from ctypes import wintypes as W
import os
from pathlib import Path
import tkinter as tk

CALLBACK_MESSAGE = 0x8001
WINDOW_PROC = C.WINFUNCTYPE(C.c_ssize_t, W.HWND, W.UINT, W.WPARAM, W.LPARAM)


class WindowClass(C.Structure):
    _fields_ = [("style", W.UINT), ("procedure", WINDOW_PROC), ("class_extra", C.c_int),
                ("window_extra", C.c_int), ("instance", W.HINSTANCE), ("icon", W.HICON),
                ("cursor", W.HANDLE), ("background", W.HBRUSH), ("menu", W.LPCWSTR), ("name", W.LPCWSTR)]


class Notification(C.Structure):
    _fields_ = [("size", W.DWORD), ("window", W.HWND), ("id", W.UINT), ("flags", W.UINT),
                ("message", W.UINT), ("icon", W.HICON), ("tip", W.WCHAR * 128),
                ("state", W.DWORD), ("state_mask", W.DWORD), ("info", W.WCHAR * 256),
                ("timeout", W.UINT), ("info_title", W.WCHAR * 64), ("info_flags", W.DWORD),
                ("guid", C.c_byte * 16), ("balloon_icon", W.HICON)]


class LiteTray:
    def __init__(self, window):
        self.window, self.visible = window, False
        self.user = C.WinDLL("user32", use_last_error=True)
        self.shell = C.WinDLL("shell32", use_last_error=True)
        kernel = C.WinDLL("kernel32", use_last_error=True)
        kernel.GetModuleHandleW.argtypes, kernel.GetModuleHandleW.restype = [W.LPCWSTR], W.HMODULE
        self.instance = kernel.GetModuleHandleW(None)
        self.user.DefWindowProcW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM]
        self.user.DefWindowProcW.restype = C.c_ssize_t
        self.user.RegisterClassW.argtypes, self.user.RegisterClassW.restype = [C.POINTER(WindowClass)], W.WORD
        self.user.UnregisterClassW.argtypes = [W.LPCWSTR, W.HINSTANCE]
        self.user.CreateWindowExW.argtypes = [W.DWORD, W.LPCWSTR, W.LPCWSTR, W.DWORD, C.c_int, C.c_int,
                                              C.c_int, C.c_int, W.HWND, W.HMENU, W.HINSTANCE, W.LPVOID]
        self.user.CreateWindowExW.restype = W.HWND
        self.user.RegisterWindowMessageW.argtypes = [W.LPCWSTR]
        self.user.RegisterWindowMessageW.restype = W.UINT
        self.user.LoadImageW.argtypes = [W.HINSTANCE, W.LPCWSTR, W.UINT, C.c_int, C.c_int, W.UINT]
        self.user.LoadImageW.restype = W.HANDLE
        self.user.LoadIconW.argtypes, self.user.LoadIconW.restype = [W.HINSTANCE, W.LPVOID], W.HICON
        self.user.DestroyIcon.argtypes = [W.HICON]
        self.user.DestroyWindow.argtypes = [W.HWND]
        self.user.SetForegroundWindow.argtypes = [W.HWND]
        self.shell.Shell_NotifyIconW.argtypes = [W.DWORD, C.POINTER(Notification)]
        self.shell.Shell_NotifyIconW.restype = W.BOOL
        self.taskbar_created = self.user.RegisterWindowMessageW("TaskbarCreated")
        self.class_name = f"CreativeAutosaveTray-{os.getpid()}-{id(self)}"
        self.callback = WINDOW_PROC(self.dispatch)
        cls = WindowClass(procedure=self.callback, instance=self.instance, name=self.class_name)
        self.atom = self.user.RegisterClassW(C.byref(cls))
        self.hwnd = None
        self.private_icon = None
        self.item = Notification(size=C.sizeof(Notification), id=1, message=CALLBACK_MESSAGE, tip="自动保存 · 观察模式")
        if self.atom:
            self.hwnd = self.user.CreateWindowExW(0, self.class_name, self.class_name, 0, 0, 0, 0, 0,
                                                  None, None, self.instance, None)
        if self.hwnd:
            icon = Path(__file__).resolve().parents[1] / "assets" / "toolbox.ico"
            self.private_icon = self.user.LoadImageW(None, str(icon), 1, 16, 16, 0x10)
            self.item.window = self.hwnd
            self.item.icon = self.private_icon or self.user.LoadIconW(None, C.c_void_p(32512))
            self.add()

    def add(self):
        self.item.flags = 1 | 2 | 4  # callback, icon, tooltip
        self.visible = bool(self.shell.Shell_NotifyIconW(0, C.byref(self.item)))
        if not self.visible and self.window.root.state() == "withdrawn":
            self.window.root.after_idle(self.window.restore)

    def dispatch(self, hwnd, message, wparam, lparam):
        if message == CALLBACK_MESSAGE and not self.window.closed:
            if lparam in (0x0202, 0x0203):  # left release or double click
                self.window.root.after_idle(self.window.restore)
            elif lparam == 0x0205:  # right release
                self.user.SetForegroundWindow(hwnd)
                self.window.root.after_idle(self.menu)
            return 0
        if message == self.taskbar_created and self.hwnd and not self.window.closed:
            self.window.root.after_idle(self.add)
            return 0
        return self.user.DefWindowProcW(hwnd, message, wparam, lparam)

    def menu(self):
        root = self.window.root
        menu = tk.Menu(root, tearoff=False)
        menu.add_command(label="打开轻量版", command=self.window.restore)
        menu.add_command(label="继续" if self.window.controller.paused else "暂停",
                         state="normal" if self.window.available else "disabled", command=self.window.toggle_pause)
        menu.add_separator()
        menu.add_command(label="退出", command=self.window.quit)
        menu.bind("<Unmap>", lambda _: root.after_idle(menu.destroy))
        menu.tk_popup(*root.winfo_pointerxy())

    def set_tooltip(self, message):
        self.item.tip = message[:127]
        if self.visible:
            self.item.flags = 4
            self.shell.Shell_NotifyIconW(1, C.byref(self.item))

    def notify(self, title, message):
        if self.visible:
            self.item.flags = 16
            self.item.info_title = title[:60]
            self.item.info = message[:240]
            self.item.info_flags = 1
            self.shell.Shell_NotifyIconW(1, C.byref(self.item))

    def close(self):
        if self.visible:
            self.shell.Shell_NotifyIconW(2, C.byref(self.item))
            self.visible = False
        if self.hwnd:
            self.user.DestroyWindow(self.hwnd)
            self.hwnd = None
        if self.atom:
            self.user.UnregisterClassW(self.class_name, self.instance)
            self.atom = 0
        if self.private_icon:
            self.user.DestroyIcon(self.private_icon)
            self.private_icon = None
