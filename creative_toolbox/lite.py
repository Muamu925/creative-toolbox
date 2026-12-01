"""Standalone, standard-library desktop UI for the shared autosave controller."""
from __future__ import annotations

import argparse
from dataclasses import replace
from datetime import datetime
import os
from pathlib import Path
import sys
import tkinter as tk
from tkinter import filedialog, messagebox, simpledialog, ttk
from uuid import uuid4

from .controller import Controller, Event
from .core import Profile
from .lite_style import BG, INK, LINE, MUTED, SURFACE, WASH, LiteStyle
from .platforms import load_backend
from .session_lock import SessionLock
from .storage import Store, data_directory, read_settings, write_settings


class RuleDialog(simpledialog.Dialog):
    def __init__(self, parent, platform, original=None, *, appearance):
        self.platform, self.original, self.appearance = platform, original, appearance
        super().__init__(parent, "编辑应用规则" if original else "添加应用规则")

    def body(self, frame):
        p = self.appearance.px
        self.configure(bg=BG)
        frame.configure(bg=BG)
        form = ttk.Frame(frame, padding=(p(18), p(16), p(18), 0))
        form.pack(fill="both", expand=True)
        for column in range(2):
            form.columnconfigure(column, weight=1, uniform="fields")
        row = self.original or Profile(uuid4().hex, "", "", self.platform)
        self.name = tk.StringVar(value=row.name)
        self.identity = tk.StringVar(value=row.identity)
        self.interval = tk.StringVar(value=str(row.interval))
        self.idle = tk.StringVar(value=str(row.idle))
        self.enabled = tk.BooleanVar(value=row.enabled)
        self.reminder = tk.BooleanVar(value=row.reminder_only)
        self.custom = tk.StringVar(value=row.custom)
        self.styles = {"跟随全局规则": "inherit", "跟随本机系统": "auto", "Ctrl+S": "windows", "自定义": "custom"}
        if self.platform == "darwin" or row.style == "macos":
            self.styles["⌘+S"] = "macos"
        self.style = tk.StringVar(value=next(label for label, value in self.styles.items() if value == row.style))
        ttk.Label(form, text="应用名称").grid(row=0, column=0, sticky="w")
        first = ttk.Entry(form, textvariable=self.name, width=37)
        first.grid(row=1, column=0, columnspan=2, sticky="ew", pady=(p(5), p(12)))
        ttk.Label(form, text="程序路径或标识").grid(row=2, column=0, sticky="w")
        program = ttk.Frame(form)
        program.grid(row=3, column=0, columnspan=2, sticky="ew", pady=(p(5), p(12)))
        ttk.Button(program, text="选择应用…", command=self.browse).pack(side="right", padx=(p(8), 0))
        ttk.Entry(program, textvariable=self.identity, width=16).pack(side="left", fill="x", expand=True)
        for col, (label, value, low, high) in enumerate((
                ("最短保存间隔（秒）", self.interval, 10, 7200), ("输入空闲（秒）", self.idle, 2, 600))):
            pad = (0, p(10)) if col == 0 else (p(10), 0)
            ttk.Label(form, text=label).grid(row=4, column=col, sticky="w", padx=pad)
            ttk.Spinbox(form, textvariable=value, from_=low, to=high, width=8).grid(
                row=5, column=col, sticky="ew", padx=pad, pady=(p(5), p(12)))
        ttk.Label(form, text="保存快捷键").grid(row=6, column=0, sticky="w")
        ttk.Label(form, text="自定义组合键").grid(row=6, column=1, sticky="w", padx=(p(10), 0))
        style = ttk.Combobox(form, textvariable=self.style, values=list(self.styles), state="readonly", width=12)
        style.grid(row=7, column=0, sticky="ew", padx=(0, p(10)), pady=(p(5), p(12)))
        custom = ttk.Entry(form, textvariable=self.custom, width=12)
        custom.grid(row=7, column=1, sticky="ew", padx=(p(10), 0), pady=(p(5), p(12)))
        def update_custom(*_):
            custom.configure(state="normal" if self.styles[self.style.get()] == "custom" else "disabled")
        style.bind("<<ComboboxSelected>>", update_custom)
        update_custom()
        ttk.Checkbutton(form, text="启用这条规则", variable=self.enabled).grid(row=8, column=0, sticky="w")
        ttk.Checkbutton(form, text="仅提醒手动保存", variable=self.reminder).grid(row=8, column=1, sticky="w",
                                                                       padx=(p(10), 0))
        self.note = ttk.Label(form, text="", style="Error.TLabel", wraplength=p(360))
        self.note.grid(row=9, column=0, columnspan=2, sticky="w")
        return first

    def browse(self):
        if self.platform == "darwin":
            import plistlib
            path = filedialog.askdirectory(parent=self, title="选择应用的 .app 目录", initialdir="/Applications")
            if not path:
                return
            try:
                with (Path(path) / "Contents" / "Info.plist").open("rb") as source:
                    identity = plistlib.load(source)["CFBundleIdentifier"]
            except (OSError, ValueError, KeyError, plistlib.InvalidFileException):
                self.note.configure(text="请选择应用本身，或直接输入 Bundle ID。")
                return
        else:
            path = filedialog.askopenfilename(parent=self, title="选择应用程序", filetypes=[("应用程序", "*.exe")])
            if not path:
                return
            identity = str(Path(path))
        self.identity.set(identity)
        if not self.name.get().strip():
            self.name.set(Path(path).stem)

    def buttonbox(self):
        p = self.appearance.px
        bar = ttk.Frame(self, padding=(p(24), p(8), p(24), p(17)))
        bar.pack(fill="x")
        ttk.Button(bar, text="保存规则", style="DialogPrimary.TButton", command=self.ok).pack(side="right")
        ttk.Button(bar, text="取消", command=self.cancel).pack(side="right", padx=(0, p(8)))
        self.bind("<Return>", self.ok)
        self.bind("<Escape>", self.cancel)

    def validate(self):
        try:
            result = Profile(self.original.id if self.original else uuid4().hex, self.name.get().strip(),
                             self.identity.get().strip(), self.platform, self.enabled.get(),
                             int(self.interval.get()), int(self.idle.get()), self.styles[self.style.get()],
                             self.custom.get().strip(), self.reminder.get())
            result.validate()
        except (ValueError, KeyError) as exc:
            self.note.configure(text=str(exc))
            return False
        self.result = result
        return True


class LiteWindow:
    def __init__(self, root, backend, store, send_lock, *, start_timer=True):
        self.root, self.store, self.backend = root, store, backend
        self.settings = store.load()
        self.controller = Controller(backend, self.settings, self.record, send_lock)
        self.timer = None
        self.closed = False
        self.tray = None
        self.available = getattr(backend, "available", True)
        self.appearance = LiteStyle(root)
        p = self.appearance.px
        self.root.title("自动保存 · 创作工具箱轻量版")
        height = min(p(618), max(p(520), self.root.winfo_screenheight() - p(66)))
        self.root.geometry(f"{p(644)}x{height}")
        self.root.minsize(p(530), p(520))
        self.root.configure(background=BG)
        self.root.protocol("WM_DELETE_WINDOW", self.quit)
        self.build_interface()
        self.recent_events = []
        self.log_problem = ""
        self.refresh_rules()
        self.update_mode()
        self.record(Event("system", "轻量版", "启动观察模式"))
        if store.warning:
            self.summary.configure(text=store.warning)
        if start_timer and self.available:
            self.tick()

    def build_interface(self):
        p = self.appearance.px
        body = ttk.Frame(self.root, padding=(p(24), p(19), p(24), p(13)))
        body.pack(fill="both", expand=True)
        body.columnconfigure(0, weight=1)
        body.rowconfigure(3, weight=1)
        header = ttk.Frame(body)
        header.grid(row=0, column=0, sticky="ew")
        self.icon = self.appearance.brand_icon()
        if self.icon:
            ttk.Label(header, image=self.icon).pack(side="left", padx=(0, p(11)))
        identity = ttk.Frame(header)
        identity.pack(side="left")
        ttk.Label(identity, text="自动保存", style="Title.TLabel").pack(anchor="w")
        ttk.Label(identity, text="创作工具箱 · 轻量版", style="Caption.TLabel").pack(anchor="w")
        self.more = ttk.Menubutton(header, text="更多 ⌄", style="Utility.TMenubutton", takefocus=True)
        menu = tk.Menu(self.more, tearoff=False, font=self.appearance.body)
        menu.add_command(label="导入规则…", command=self.import_rules)
        menu.add_command(label="导出规则…", command=self.export_rules)
        menu.add_command(label="重新计时", command=self.restart)
        menu.add_separator()
        menu.add_command(label="移除选中规则", command=self.remove_rule)
        self.remove_item = menu.index("end")
        menu.add_command(label="退出轻量版", command=self.quit)
        self.more.configure(menu=menu)
        self.menu = menu
        self.more.pack(side="right", padx=(p(4), 0))
        ttk.Button(header, text="活动记录", style="Utility.TButton", command=self.show_events).pack(side="right")

        status = ttk.Frame(body, padding=(p(17), p(14)), style="Status.TFrame")
        status.grid(row=1, column=0, sticky="ew", pady=(p(15), p(16)))
        state = ttk.Frame(status, style="StatusBody.TFrame")
        state.pack(fill="x")
        self.status_art = ttk.Label(state, style="ModeNote.TLabel")
        self.status_art.pack(side="right")
        mode_body = ttk.Frame(state, style="StatusBody.TFrame")
        mode_body.pack(side="left", fill="x", expand=True)
        self.mode = ttk.Label(mode_body, style="Mode.TLabel")
        self.mode.pack(anchor="w")
        self.mode_note = ttk.Label(mode_body, style="ModeNote.TLabel")
        self.mode_note.pack(anchor="w", pady=(p(2), 0))
        tk.Frame(status, height=max(1, p(1)), bg=LINE).pack(fill="x", pady=(p(8), p(8)))
        front = ttk.Frame(status, style="StatusBody.TFrame")
        front.pack(fill="x")
        front.columnconfigure(0, minsize=p(132))
        front.columnconfigure(1, weight=1)
        self.live = ttk.Label(front, text="等待前台应用", style="Live.TLabel", wraplength=p(126))
        self.live.grid(row=0, column=0, sticky="nw")
        self.detail = ttk.Label(front, text="在下方启用一条应用规则。", style="ModeNote.TLabel",
                                wraplength=p(300))
        self.detail.grid(row=0, column=1, sticky="ew")
        controls = ttk.Frame(status, style="StatusBody.TFrame")
        controls.pack(fill="x", pady=(p(10), 0))
        self.arm_button = ttk.Button(controls, text="开启自动保存", style="Primary.TButton", command=self.toggle_armed)
        self.arm_button.pack(side="left")
        self.pause_button = ttk.Button(controls, text="暂停", style="OnStatus.TButton", command=self.toggle_pause)
        self.pause_button.pack(side="left", padx=(p(7), 0))
        ttk.Button(controls, text="后台运行", style="OnStatus.TButton", command=self.background).pack(side="right")

        section = ttk.Frame(body)
        section.grid(row=2, column=0, sticky="ew", pady=(0, p(6)))
        ttk.Label(section, text="应用规则", style="Section.TLabel").pack(side="left")
        self.rule_count = ttk.Label(section, style="Caption.TLabel")
        self.rule_count.pack(side="left", padx=(p(10), 0))
        ttk.Button(section, text="＋ 添加应用", command=lambda: self.edit_rule(new=True)).pack(side="right")
        table_frame = ttk.Frame(body, style="Paper.TFrame", padding=(p(10), p(8)))
        table_frame.grid(row=3, column=0, sticky="nsew")
        self.rules = ttk.Treeview(table_frame, columns=("app", "mode", "interval"), show="headings",
                                  selectmode="browse", height=4)
        for key, title, width in (("app", "应用", 195), ("mode", "规则状态", 128), ("interval", "间隔 / 空闲", 120)):
            self.rules.heading(key, text=title, anchor="w")
            self.rules.column(key, width=p(width), minwidth=p(120 if key == "app" else 105), anchor="w",
                              stretch=key == "app")
        self.rules.tag_configure("even", background="#f8fafc")
        self.rules.tag_configure("inactive", foreground=MUTED)
        self.rules.tag_configure("enabled", foreground="#29527b")
        self.scroll = ttk.Scrollbar(table_frame, orient="vertical", command=self.rules.yview)
        self.scroll.grid(row=0, column=1, sticky="ns")
        self.rules.configure(yscrollcommand=self.update_scrollbar)
        self.rules.grid(row=0, column=0, sticky="nsew")
        table_frame.rowconfigure(0, weight=1)
        table_frame.columnconfigure(0, weight=1)
        self.empty_rules = ttk.Label(table_frame, text="暂无规则。添加一个应用开始观察。",
                                     padding=p(10), background=SURFACE, foreground=MUTED)
        self.rules.bind("<Double-1>", lambda _: self.edit_rule())
        self.rules.bind("<Return>", lambda _: self.edit_rule())
        self.rules.bind("<<TreeviewSelect>>", lambda _: self.update_selection())
        actions = ttk.Frame(body)
        actions.grid(row=4, column=0, sticky="ew", pady=(p(8), p(9)))
        self.edit_button = ttk.Button(actions, text="编辑规则…", style="Utility.TButton", command=self.edit_rule)
        self.edit_button.pack(side="left")
        self.enable_button = ttk.Button(actions, text="启用规则", command=self.flip_rule)
        self.enable_button.pack(side="right")
        tk.Frame(body, height=max(1, p(1)), bg=LINE).grid(row=5, column=0, sticky="ew", pady=(0, p(7)))
        self.summary = ttk.Label(body, style="Caption.TLabel", wraplength=p(466))
        self.summary.grid(row=6, column=0, sticky="ew")

    def update_scrollbar(self, first, last):
        self.scroll.set(first, last)
        needed = float(first) > 0 or float(last) < 1
        shown = self.scroll.winfo_manager() == "grid"
        if shown and not needed:
            self.scroll.grid_remove()
        elif needed and not shown:
            self.scroll.grid()

    def selected(self):
        keys = self.rules.selection()
        return next((p for p in self.settings.profiles if keys and p.id == keys[0]), None)

    def refresh_rules(self, wanted=None):
        current = self.selected()
        wanted = wanted or (current.id if current else None)
        self.rules.delete(*self.rules.get_children())
        enabled = 0
        for index, rule in enumerate(self.settings.profiles):
            local = rule.platform == self.backend.platform
            on = local and rule.enabled
            enabled += on
            if not local:
                mode = "其他系统"
            elif rule.reminder_only:
                mode = "仅提醒" if on else "未启用 · 仅提醒"
            else:
                mode = "自动保存" if on else "未启用"
            tags = ["enabled" if on else "inactive"]
            if index % 2:
                tags.append("even")
            self.rules.insert("", "end", iid=rule.id, tags=tags,
                              values=(f"  {rule.name}", f"  {mode}", f"  {rule.interval} / {rule.idle} 秒"))
        keys = self.rules.get_children()
        self.rule_count.configure(text=f"{enabled} 条启用")
        if keys:
            key = wanted if wanted in keys else keys[0]
            self.rules.selection_set(key)
            self.rules.focus(key)
            self.rules.see(key)
            self.empty_rules.place_forget()
        else:
            self.empty_rules.place(x=self.appearance.px(12), y=self.appearance.px(42))
        self.update_selection()

    def update_selection(self):
        rule = self.selected()
        local = rule is not None and rule.platform == self.backend.platform
        state = "normal" if local else "disabled"
        self.edit_button.configure(state=state)
        self.enable_button.configure(state=state, text="停用规则" if rule and rule.enabled else "启用规则")
        self.menu.entryconfigure(self.remove_item, state="normal" if rule else "disabled")

    def commit(self, candidate, wanted=None, *, replacing=False):
        if self.store.warning and not replacing:
            messagebox.showwarning("规则文件需要恢复", self.store.warning + "\n可在「更多」中导入备份的规则。", parent=self.root)
            return False
        try:
            self.store.save(candidate)
        except (OSError, ValueError) as exc:
            messagebox.showerror("规则未保存", str(exc), parent=self.root)
            return False
        self.controller.disarm()
        self.controller.paused = False
        self.store.warning = ""
        self.settings = self.controller.settings = candidate
        self.refresh_rules(wanted)
        self.update_mode()
        self.record(Event("system", "应用规则", "规则已保存，当前为观察模式"))
        return True

    def edit_rule(self, new=False):
        original = None if new else self.selected()
        if not new and (not original or original.platform != self.backend.platform):
            return
        dialog = RuleDialog(self.root, self.backend.platform, original, appearance=self.appearance)
        if dialog.result:
            row = dialog.result
            candidate = [row if p.id == row.id else p for p in self.settings.profiles]
            if new:
                candidate.append(row)
            self.commit(replace(self.settings, profiles=candidate), row.id)

    def flip_rule(self):
        rule = self.selected()
        if rule and rule.platform == self.backend.platform:
            rows = [replace(p, enabled=not p.enabled) if p.id == rule.id else p for p in self.settings.profiles]
            self.commit(replace(self.settings, profiles=rows), rule.id)

    def remove_rule(self):
        row = self.selected()
        if row and messagebox.askyesno("移除这条规则", f"移除「{row.name}」的保存规则？", parent=self.root):
            self.commit(replace(self.settings, profiles=[p for p in self.settings.profiles if p.id != row.id]))

    def import_rules(self):
        path = filedialog.askopenfilename(parent=self.root, title="选择轻量版或完整版的规则", filetypes=[("应用规则", "*.json")])
        if not path:
            return
        try:
            candidate = read_settings(Path(path), self.backend.platform)
        except (ValueError, OSError, TypeError, KeyError, RecursionError) as exc:
            messagebox.showerror("规则未导入", str(exc), parent=self.root)
            return
        if messagebox.askyesno("导入应用规则", f"用文件中的 {len(candidate.profiles)} 条规则替换当前规则？", parent=self.root):
            self.commit(candidate, replacing=True)

    def export_rules(self):
        path = filedialog.asksaveasfilename(parent=self.root, title="导出应用规则", initialfile="settings.json",
                                            defaultextension=".json", filetypes=[("应用规则", "*.json")])
        if path:
            try:
                write_settings(Path(path), self.settings, self.backend.platform)
            except (ValueError, OSError) as exc:
                messagebox.showerror("导出失败", str(exc), parent=self.root)
            else:
                self.record(Event("system", "应用规则", "规则已导出"))

    def toggle_armed(self):
        if self.controller.automatic:
            self.controller.disarm()
            self.controller.paused = False
        else:
            if not any(p.enabled and p.platform == self.backend.platform for p in self.settings.profiles):
                messagebox.showinfo("先选择应用", "从列表启用一条规则，或点击「添加应用」。", parent=self.root)
                self.rules.focus_set()
                return
            if not messagebox.askyesno("开启本次自动保存", "将向已启用的前台应用发送保存快捷键。请先手动保存文件并确认快捷键。是否开启？",
                                       parent=self.root, default="no"):
                return
            try:
                self.controller.arm()
            except (ValueError, OSError) as exc:
                messagebox.showwarning("未能开启自动保存", str(exc), parent=self.root)
                return
        self.update_mode()
        self.record(Event("system", "轻量版", self.mode.cget("text")))

    def toggle_pause(self):
        self.controller.paused = not self.controller.paused
        self.restart()

    def restart(self):
        self.controller.restart()
        self.update_mode()
        self.record(Event("system", "轻量版", self.mode.cget("text") + " · 已重新计时"))

    def update_mode(self):
        automatic, paused = self.controller.automatic, self.controller.paused
        if not self.available:
            mode, note, mark = "保护不可用", "请检查系统依赖后重新打开。", "unavailable"
        elif paused:
            mode, note, mark = "已暂停", "继续后重新计时。", "pause"
        elif automatic:
            mode, note, mark = "自动保存中", "符合条件时执行当前应用的规则。", "auto"
        else:
            mode, note, mark = "观察模式", "检查保存时机，暂不发送快捷键。", "observe"
        self.mode.configure(text=mode)
        self.mode_note.configure(text=note)
        self.status_art.configure(image=self.appearance.status_image(mark))
        self.arm_button.configure(text="切回观察" if automatic else "开启自动保存",
                                  style="OnStatus.TButton" if automatic else "Primary.TButton",
                                  state="normal" if self.available else "disabled")
        self.pause_button.configure(text="继续" if paused else "暂停", state="normal" if self.available else "disabled")
        if not self.available:
            self.detail.configure(text="自动保存服务暂时不可用。请检查系统依赖后重新打开。")
        if self.tray:
            self.tray.set_tooltip("自动保存 · " + self.mode.cget("text"))

    def tick(self):
        if self.closed:
            return
        try:
            snapshot, decision = self.controller.tick()
            target = snapshot.target
            app_name = target.name if target and target.pid != os.getpid() else "等待目标应用"
            self.live.configure(text=app_name)
            remaining = f" · {decision.remaining} 秒" if decision.remaining else ""
            self.detail.configure(text=decision.message + remaining)
        except (OSError, RuntimeError, ValueError) as exc:
            self.controller.disarm()
            self.update_mode()
            self.detail.configure(text=f"系统状态读取失败（{type(exc).__name__}），已回到观察模式。")
        self.timer = self.root.after(500, self.tick)

    def record(self, event):
        stamp = datetime.now().strftime("%H:%M:%S")
        line = stamp + "  " + event.app + " · " + event.message
        self.recent_events = [*self.recent_events[-99:], line]
        try:
            self.store.event(event.kind, event.app, event.message)
            self.log_problem = ""
        except OSError:
            self.log_problem = " · 日志暂时只保存在本次窗口"
        self.summary.configure(text=f"{stamp}   {event.message}{self.log_problem}")
        if event.kind in ("reminder", "error") and self.tray:
            self.tray.notify(event.app, event.message)
        elif event.kind == "reminder":
            self.root.bell()

    def show_events(self):
        p = self.appearance.px
        dialog = tk.Toplevel(self.root)
        dialog.title("本次活动记录")
        dialog.transient(self.root)
        dialog.configure(background=BG)
        dialog.geometry(f"{p(560)}x{p(365)}")
        body = ttk.Frame(dialog, padding=p(18))
        body.pack(fill="both", expand=True)
        ttk.Label(body, text="本次活动记录", style="Section.TLabel").pack(anchor="w", pady=(0, p(10)))
        paper = ttk.Frame(body, style="Paper.TFrame", padding=p(9))
        paper.pack(fill="both", expand=True)
        view = tk.Text(paper, wrap="word", width=1, height=1, padx=p(5), pady=p(4),
                       font=self.appearance.body, background=SURFACE, foreground=INK, relief="flat",
                       highlightthickness=1, highlightbackground=SURFACE, highlightcolor="#9db5eb")
        scroll = ttk.Scrollbar(paper, orient="vertical", command=view.yview)
        scroll.pack(side="right", fill="y")
        view.configure(yscrollcommand=scroll.set)
        view.pack(side="left", fill="both", expand=True)
        view.insert("end", "\n".join(self.recent_events))
        view.configure(state="disabled")
        view.see("end")
        close = ttk.Button(body, text="关闭", command=dialog.destroy)
        close.pack(anchor="e", pady=(p(10), 0))
        close.focus_set()
        dialog.bind("<Escape>", lambda _: dialog.destroy())

    def background(self):
        if self.tray and self.tray.visible:
            self.root.withdraw()
        else:
            self.root.iconify()

    def restore(self):
        self.root.deiconify()
        self.root.lift()
        self.root.focus_set()

    def quit(self):
        if self.closed:
            return
        self.closed = True
        self.controller.disarm()
        if self.timer is not None:
            self.root.after_cancel(self.timer)
        if self.tray:
            self.tray.close()
        self.root.destroy()


def main(argv=None):
    parser = argparse.ArgumentParser(description="Creative Toolbox Autosave Lite")
    parser.add_argument("--data-dir", type=Path)
    parser.add_argument("--quit-after", type=int, help="Quit after N seconds for startup verification")
    args = parser.parse_args(argv)
    if sys.platform == "win32":
        import ctypes
        ctypes.windll.user32.SetProcessDPIAware()
    root = tk.Tk()
    root.withdraw()
    root_path = args.data_dir or data_directory().with_name("CreativeToolboxLite")
    instance = SessionLock(root_path / "instance.guard")
    try:
        if not instance.acquire():
            messagebox.showinfo("轻量版已在运行", "请从任务栏或通知区域打开已有窗口。", parent=root)
            root.destroy()
            return 0
        window = LiteWindow(root, load_backend(), Store(root_path, sys.platform),
                            SessionLock(data_directory() / "autosave.guard"))
        icon_path = Path(__file__).with_name("resources") / "toolbox-32.png"
        if icon_path.is_file():
            root.iconphoto(True, tk.PhotoImage(file=str(icon_path)))
        if sys.platform == "win32":
            from .lite_tray import LiteTray
            window.tray = LiteTray(window)
        root.deiconify()
        if args.quit_after is not None:
            root.after(max(1, args.quit_after) * 1000, window.quit)
        root.mainloop()
    finally:
        instance.release()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
