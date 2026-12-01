from __future__ import annotations

import os
import plistlib
import sys
import uuid
from dataclasses import replace
from datetime import datetime
from pathlib import Path

from PySide6.QtCore import Qt, QTimer, QUrl, QSize
from PySide6.QtGui import QDesktopServices, QFont, QIcon, QAction, QShortcut, QKeySequence
from PySide6.QtWidgets import (
    QApplication, QCheckBox, QComboBox, QDialog, QDialogButtonBox, QFileDialog,
    QFormLayout, QFrame, QHBoxLayout, QHeaderView, QLabel, QLineEdit, QMainWindow,
    QMenu, QMessageBox, QPushButton, QScrollArea, QSizePolicy, QSpinBox,
    QStackedWidget, QSystemTrayIcon, QTableWidget, QTableWidgetItem, QVBoxLayout, QWidget,
)

from . import __version__
from .workspace import TOOL_BY_ID, WorkspaceStore
from .workspace_ui import WorkspacePage
from .controller import Controller, Event
from .core import Profile, resolve_shortcut
from .storage import Settings, Store


from .theme import STYLE, WorkspaceCanvas, GlassPanel, application_icon, icon
from .appearance import AppearanceStore
from .motion import MotionStack, NavigationMotion, FeedbackToast


def label(text: str, name: str = "", wrap: bool = False) -> QLabel:
    item = QLabel(text)
    item.setObjectName(name)
    item.setWordWrap(wrap)
    return item


def button(text: str, callback=None, primary=False) -> QPushButton:
    item = QPushButton(text)
    if primary:
        item.setObjectName("primary")
    if callback:
        item.clicked.connect(callback)
    return item


def panel(name="card") -> tuple[QFrame, QVBoxLayout]:
    frame = QFrame()
    frame.setObjectName(name)
    layout = QVBoxLayout(frame)
    layout.setContentsMargins(22, 20, 22, 20)
    layout.setSpacing(12)
    return frame, layout


def app_icon() -> QIcon:
    return application_icon()


def style_combo(platform: str, inherit=False) -> QComboBox:
    box = QComboBox()
    if inherit:
        box.addItem("继承全局设置", "inherit")
    box.addItem("自动跟随系统", "auto")
    box.addItem("Windows · Ctrl+S", "windows")
    box.addItem("macOS · ⌘+S" + ("（此系统不可用）" if platform != "darwin" else ""), "macos")
    if platform != "darwin":
        box.model().item(box.findData("macos")).setEnabled(False)
    box.addItem("自定义组合键", "custom")
    return box


class ShortcutInput(QLineEdit):
    def __init__(self, text: str, platform: str):
        super().__init__(text)
        self.platform, self.recording = platform, False
        self.setPlaceholderText("例如 Ctrl+Shift+S 或 Cmd+S")

    def record(self):
        self.recording = True
        self.setPlaceholderText("按下组合键；Esc 取消录制")
        self.setFocus()
        self.selectAll()

    def focusOutEvent(self, event):
        self.recording = False
        super().focusOutEvent(event)

    def keyPressEvent(self, event):
        if not self.recording:
            return super().keyPressEvent(event)
        if event.key() == Qt.Key.Key_Escape:
            self.recording = False
            return
        mods = event.modifiers()
        values = []
        # Qt swaps Control/Meta semantics on macOS to keep standard shortcuts portable.
        if mods & Qt.KeyboardModifier.ControlModifier:
            values.append("Cmd" if self.platform == "darwin" else "Ctrl")
        if mods & Qt.KeyboardModifier.MetaModifier:
            values.append("Ctrl" if self.platform == "darwin" else "Cmd")
        if mods & Qt.KeyboardModifier.AltModifier:
            values.append("Alt")
        if mods & Qt.KeyboardModifier.ShiftModifier:
            values.append("Shift")
        key = event.key()
        main = chr(key) if 48 <= key <= 90 else ""
        if Qt.Key.Key_F1 <= key <= Qt.Key.Key_F12:
            main = f"F{key - Qt.Key.Key_F1 + 1}"
        if main and values:
            self.setText("+".join((*values, main)))
            self.recording = False
        event.accept()


class ProfileDialog(QDialog):
    def __init__(self, platform: str, existing: Profile | None = None, parent=None):
        super().__init__(parent)
        self.platform, self.existing, self.result_profile = platform, existing, None
        self.setWindowTitle("应用保护规则")
        self.setMinimumWidth(530)
        layout = QVBoxLayout(self)
        layout.setContentsMargins(26, 24, 26, 24)
        layout.setSpacing(16)
        layout.addWidget(label("应用保护规则配置", "section"))
        layout.addWidget(label("通过程序身份匹配，不依赖窗口标题或软件品牌。", "muted", True))
        form = QFormLayout()
        form.setSpacing(12)
        self.name = QLineEdit(existing.name if existing else "")
        self.identity = QLineEdit(existing.identity if existing else "")
        self.identity.setPlaceholderText("例如 C:\\Apps\\Editor.exe" if platform == "win32" else "例如 com.vendor.editor")
        identity_row = QHBoxLayout()
        identity_row.addWidget(self.identity, 1)
        identity_row.addWidget(button("选择程序", self.browse))
        form.addRow("应用名称", self.name)
        form.addRow("程序路径 / 名称" if platform == "win32" else "应用 Bundle ID", identity_row)
        self.enabled = QCheckBox("启用此应用的规则")
        self.enabled.setChecked(existing.enabled if existing else True)
        form.addRow("保护状态", self.enabled)
        self.interval = QSpinBox()
        self.interval.setRange(10, 7200)
        self.interval.setSuffix(" 秒")
        self.interval.setValue(existing.interval if existing else 120)
        self.idle = QSpinBox()
        self.idle.setRange(2, 600)
        self.idle.setSuffix(" 秒")
        self.idle.setValue(existing.idle if existing else 8)
        form.addRow("请求最短间隔", self.interval)
        form.addRow("输入空闲时间", self.idle)
        self.style = style_combo(platform, True)
        self.style.setCurrentIndex(self.style.findData(existing.style if existing else "inherit"))
        self.custom = ShortcutInput(existing.custom if existing else ("Cmd+S" if platform == "darwin" else "Ctrl+S"), platform)
        self.record = button("录制", self.custom.record)
        row = QHBoxLayout()
        row.addWidget(self.custom, 1)
        row.addWidget(self.record)
        form.addRow("保存快捷键", self.style)
        form.addRow("自定义组合键", row)
        self.style.currentIndexChanged.connect(self.update_custom)
        self.update_custom()
        self.reminder = QCheckBox("仅提醒，不自动发送按键")
        self.reminder.setChecked(existing.reminder_only if existing else False)
        form.addRow("应用模式", self.reminder)
        layout.addLayout(form)
        layout.addWidget(label("录音、演奏、播放或渲染可能发生在输入空闲时。\n当前版本无法读取这些内部状态，建议相关软件先使用「仅提醒」。", "muted", True))
        self.error = label("", "muted", True)
        layout.addWidget(self.error)
        buttons = QDialogButtonBox()
        buttons.addButton("取消", QDialogButtonBox.ButtonRole.RejectRole)
        save = buttons.addButton("保存规则", QDialogButtonBox.ButtonRole.AcceptRole)
        save.setObjectName("primary")
        buttons.accepted.connect(self.accept_profile)
        buttons.rejected.connect(self.reject)
        layout.addWidget(buttons)

    def update_custom(self):
        active = self.style.currentData() == "custom"
        self.custom.setEnabled(active)
        self.record.setEnabled(active)

    def browse(self):
        if self.platform == "darwin":
            path = QFileDialog.getExistingDirectory(self, "选择 .app 应用", "/Applications")
            if path:
                try:
                    with (Path(path) / "Contents" / "Info.plist").open("rb") as stream:
                        info = plistlib.load(stream)
                    self.identity.setText(info["CFBundleIdentifier"])
                    self.name.setText(info.get("CFBundleDisplayName", Path(path).stem))
                except (OSError, KeyError, ValueError):
                    self.error.setText("请选择有效的 .app，或从前台应用自动添加。")
        else:
            path, _ = QFileDialog.getOpenFileName(self, "选择应用程序", "", "应用程序 (*.exe)")
            if path:
                self.identity.setText(str(Path(path)))
                if not self.name.text():
                    self.name.setText(Path(path).stem)

    def accept_profile(self):
        try:
            self.result_profile = Profile(
                self.existing.id if self.existing else uuid.uuid4().hex,
                self.name.text().strip(), self.identity.text().strip(), self.platform,
                self.enabled.isChecked(), self.interval.value(), self.idle.value(),
                self.style.currentData(), self.custom.text().strip(), self.reminder.isChecked())
            self.result_profile.validate()
        except ValueError as exc:
            self.error.setText(str(exc))
            return
        self.accept()


class MainWindow(QMainWindow):
    def __init__(self, backend, store: Store, settings: Settings, start_timer=True, send_lock=None):
        super().__init__()
        self.store, self.settings, self.backend = store, settings, backend
        self.is_mac = store.platform == "darwin"
        self.controller = Controller(backend, settings, self.on_event, send_lock)
        self.events: list[tuple[str, Event]] = []
        self.quitting = False
        self.backup_busy = False
        self.capture_seconds = 0
        self.protection_available = getattr(backend, "available", True)
        self.protection_reason = getattr(backend, "unavailable_reason", "")
        self.workspace = WorkspaceStore(store.root / "workspace.json")
        self.tool_pages = {}
        self.help_page = None
        self.help_topic = "start"
        self.setWindowTitle("创作工具箱 · Creative Toolbox")
        self.setWindowIcon(app_icon())
        self.resize(1180, 800)
        self.setMinimumSize(1020, 680 if self.is_mac else 720)
        self.appearance = AppearanceStore(store.root / "appearance.json")
        central = WorkspaceCanvas(self.appearance.reduced)
        self.canvas = central
        root = QHBoxLayout(central)
        root.setContentsMargins(0, 0, 0, 0) if self.is_mac else root.setContentsMargins(12, 12, 12, 12)
        root.setSpacing(0 if self.is_mac else 20)
        self.setCentralWidget(central)
        sidebar = GlassPanel(self.appearance.reduced)
        self.sidebar_material = sidebar
        sidebar.setObjectName("sidebar")
        sidebar.setFixedWidth(204 if self.is_mac else 190)
        if self.is_mac:
            sidebar.radius = 0
        side = QVBoxLayout(sidebar)
        side.setContentsMargins(14, 22, 14, 18)
        side.setSpacing(8)
        if self.is_mac:
            brand_row = QHBoxLayout()
            logo = label("")
            logo.setPixmap(app_icon().pixmap(34, 34))
            brand_row.addWidget(logo)
            brand_row.addWidget(label("创作工具箱", "brand"))
            brand_row.addStretch()
            side.addLayout(brand_row)
            side.addSpacing(22)
        else:
            logo = label("")
            logo.setPixmap(app_icon().pixmap(54, 54))
            side.addWidget(logo)
            side.addSpacing(10)
            side.addWidget(label("创作工具箱", "brand"))
            side.addWidget(label("CREATIVE TOOLBOX"))
            side.addSpacing(24)
        side.addWidget(label("工作空间", "eyebrow"))
        self.nav = {}
        for key, name in (("home", "首页"), ("library", "资源库"), ("projects", "项目"), ("tools", "工具")):
            nav = button("工作台" if self.is_mac and key == "home" else name, lambda checked=False, route=key: self.navigate(route))
            nav.setCheckable(True)
            nav.setIcon(icon(key))
            nav.setIconSize(QSize(20, 20))
            side.addWidget(nav)
            self.nav[key] = nav
        self.tool_nav = {}
        if self.is_mac:
            side.addSpacing(22)
            side.addWidget(label("创作工具", "eyebrow"))
            for key in ("assets", "fonts", "palettes", "calculators"):
                nav = button(TOOL_BY_ID[key].name, lambda checked=False, tool=key: self.open_tool(tool))
                nav.setCheckable(True)
                nav.setIcon(icon(key))
                nav.setIconSize(QSize(18, 18))
                side.addWidget(nav)
                self.tool_nav[key] = nav
        side.addStretch()
        for key, name in (("protection", "创作保护"), ("settings", "设置"), ("help", "帮助")):
            nav = button("工作台" if self.is_mac and key == "home" else name, lambda checked=False, route=key: self.navigate(route))
            nav.setCheckable(True)
            nav.setIcon(icon(key))
            nav.setIconSize(QSize(20, 20))
            side.addWidget(nav)
            self.nav[key] = nav
        side.addWidget(label(f"本地运行  /  v{__version__}"))
        self.nav_motion = NavigationMotion(sidebar, self.appearance.reduced_motion)
        root.addWidget(sidebar)
        content = QVBoxLayout()
        content.setContentsMargins(26, 14, 26, 12) if self.is_mac else content.setContentsMargins(0, 0, 12, 4)
        content.setSpacing(20 if self.is_mac else 18)
        self.top_material = GlassPanel(self.appearance.reduced, radius=16)
        top = QHBoxLayout(self.top_material)
        top.setContentsMargins(16, 8, 12, 8)
        self.breadcrumb = label("工作空间  /  首页", "eyebrow")
        top.addWidget(self.breadcrumb)
        top.addStretch()
        if self.is_mac:
            quick_open = button("搜索工具    ⌘ K", lambda: self.mac_desktop.show_launcher())
            quick_open.setObjectName("macSearch")
            quick_open.setAccessibleName("快速打开工具，Command K")
            top.addWidget(quick_open)
        help_action = button("本页帮助", lambda: self.open_help())
        help_action.setObjectName("secondary")
        help_action.setToolTip("查看当前功能说明 · F1")
        top.addWidget(help_action)
        self.top_material.setToolTip(backend.label)
        self.mode_badge = button("●  观察模式", lambda: self.navigate("protection"))
        self.mode_badge.setToolTip("打开创作保护，查看状态或暂停")
        top.addWidget(self.mode_badge)
        content.addWidget(self.top_material)
        self.protection_tabs = QWidget()
        tabs = QHBoxLayout(self.protection_tabs)
        tabs.setContentsMargins(0, 0, 0, 0)
        self.protection_nav = []
        for index, title in enumerate(("保护状态", "应用规则", "活动记录")):
            action = button(title, lambda checked=False, i=index: self.switch_page(i))
            action.setCheckable(True)
            self.protection_nav.append(action)
            tabs.addWidget(action)
        tabs.addStretch()
        content.addWidget(self.protection_tabs)
        self.pages = MotionStack(self.appearance.reduced_motion)
        self.feedback_toast = FeedbackToast(central, self.appearance.reduced_motion)
        content.addWidget(self.pages, 1)
        root.addLayout(content, 1)
        self.build_dashboard()
        self.build_profiles()
        self.build_events()
        self.build_preferences()
        self.entry_pages = {}
        for kind in ("home", "library", "tools"):
            if self.is_mac and kind == "home":
                from .mac_workspace import MacHomePage
                page = MacHomePage(self.workspace)
            else:
                page = WorkspacePage(kind, self.workspace, self.protection_reason)
            page.open_requested.connect(self.open_tool)
            page.favorite_requested.connect(self.toggle_tool_favorite)
            page.directory_requested.connect(lambda: self.navigate("tools"))
            page.help_requested.connect(lambda: self.open_help("start"))
            if kind == "library":
                from .resource_ui import ResourceSearch, run_backup
                self.resource_search = ResourceSearch(self.store.root, page)
                self.resource_search.open_requested.connect(self.open_resource)
                self.resource_search.backup_requested.connect(lambda restore: run_backup(self, restore))
                page.layout().insertWidget(3, self.resource_search)
                self.resource_search.query_active.connect(lambda active, target=page: (
                    target.scroll.setVisible(not active), target.layout().setStretch(3, int(active))))
            self.pages.addWidget(page)
            self.entry_pages[kind] = page
        bottom = QHBoxLayout()
        self.footer = label("资料保存在此 Mac    ·    ⌘ K 快速打开    ·    ⌘ , 设置" if self.is_mac else "资料保存在本机 · F1 查看帮助", "muted", True)
        bottom.addWidget(self.footer, 1)
        content.addLayout(bottom)
        self.help_shortcut = QShortcut(QKeySequence("F1"), self)
        self.help_shortcut.activated.connect(lambda: self.open_help())
        self.make_tray()
        if self.is_mac:
            from .mac_desktop import MacDesktop
            self.mac_desktop = MacDesktop(self)
        self.navigate("home")
        self.refresh_profiles()
        self.timer = QTimer(self)
        self.timer.setInterval(500)
        self.timer.timeout.connect(self.tick)
        if start_timer and self.protection_available:
            self.timer.start()
        self.update_mode()
        self.tick()
        self.on_event(Event("system", "工具箱", "已启动观察模式；自动保存需本次手动开启"))
        if not self.protection_available:
            self.on_event(Event("error", "系统适配", self.protection_reason))
        if store.warning:
            self.on_event(Event("error", "配置", store.warning))

    def page(self, title: str, subtitle: str):
        page = QWidget()
        layout = QVBoxLayout(page)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(16)
        layout.addWidget(label(title, "title"))
        layout.addWidget(label(subtitle, "muted", True))
        scroll = QScrollArea()
        scroll.setWidgetResizable(True)
        scroll.setWidget(page)
        page.setAutoFillBackground(False)
        self.pages.addWidget(scroll)
        return layout

    def build_dashboard(self):
        layout = self.page("创作保护", "在输入空闲时执行保存规则。启用前请通过观察模式确认触发条件。")
        hero, hero_layout = panel("hero")
        header = QHBoxLayout()
        header.addWidget(label("自动保存", "eyebrow"))
        header.addStretch()
        self.profile_count = label("0 个应用已启用", "muted")
        header.addWidget(self.profile_count)
        hero_layout.addLayout(header)
        self.hero_title = label("观察模式", "heroTitle")
        hero_layout.addWidget(self.hero_title)
        self.hero_description = label("观察模式只显示何时满足规则，不会向其他应用发送按键。", "muted", True)
        hero_layout.addWidget(self.hero_description)
        row = QHBoxLayout()
        self.arm_button = button("开启自动保存", self.toggle_automatic, True)
        self.pause_button = button("暂停", self.toggle_pause)
        row.addWidget(self.arm_button)
        row.addWidget(self.pause_button)
        row.addStretch()
        self.restart_button = button("重新开始", self.restart)
        row.addWidget(self.restart_button)
        hero_layout.addLayout(row)
        layout.addWidget(hero)
        metrics = QHBoxLayout()
        metrics.setSpacing(12)
        self.idle_metric, self.request_metric, self.observe_metric = label("0s", "metric"), label("0", "metric"), label("0", "metric")
        for heading, value, hint in (("输入空闲", self.idle_metric, "鼠标 / 键盘活动间隙"),
                                     ("保存请求", self.request_metric, "本次运行 · 非成功次数"),
                                     ("观察记录", self.observe_metric, "本次运行 · 未发送按键")):
            box, col = panel()
            col.setSpacing(5)
            col.addWidget(label(heading, "muted"))
            col.addWidget(value)
            col.addWidget(label(hint, "muted"))
            metrics.addWidget(box, 1)
        layout.addLayout(metrics)
        live, live_layout = panel()
        row = QHBoxLayout()
        row.addWidget(label("当前状态", "section"))
        row.addStretch()
        row.addWidget(button("管理应用 →", lambda: self.switch_page(1)))
        live_layout.addLayout(row)
        self.live_app = label("等待前台应用", "section")
        self.live_title = label("", "muted")
        self.live_title.setMaximumWidth(760)
        self.live_state = label("", "", True)
        self.live_shortcut = label("", "muted", True)
        live_layout.addWidget(self.live_app)
        live_layout.addWidget(self.live_title)
        live_layout.addWidget(self.live_state)
        live_layout.addWidget(self.live_shortcut)
        layout.addWidget(live)
        layout.addWidget(label("初版能力：识别前台应用与输入状态。录音、渲染、未命名文档和保存结果仍需人工确认。", "muted", True))
        layout.addStretch()

    def build_profiles(self):
        layout = self.page("应用规则", "预设默认关闭。添加正在使用的软件，再设置保存节奏。")
        bar = QHBoxLayout()
        bar.addWidget(button("＋ 添加应用", self.add_profile, True))
        self.capture_button = button("从前台应用添加", self.begin_capture)
        bar.addWidget(self.capture_button)
        bar.addStretch()
        bar.addWidget(button("编辑", self.edit_profile))
        bar.addWidget(button("启用 / 停用", self.flip_profile))
        delete = button("移除", self.remove_profile)
        delete.setObjectName("danger")
        bar.addWidget(delete)
        layout.addLayout(bar)
        self.profile_table = QTableWidget(0, 5)
        self.profile_table.setHorizontalHeaderLabels(["应用", "保护", "保存快捷键", "间隔 / 空闲", "模式"])
        self.profile_table.horizontalHeader().setSectionResizeMode(QHeaderView.ResizeMode.Stretch)
        self.profile_table.horizontalHeader().setSectionResizeMode(0, QHeaderView.ResizeMode.Interactive)
        self.profile_table.setColumnWidth(0, 200)
        self.profile_table.verticalHeader().hide()
        self.profile_table.setSelectionBehavior(QTableWidget.SelectionBehavior.SelectRows)
        self.profile_table.setSelectionMode(QTableWidget.SelectionMode.SingleSelection)
        self.profile_table.setEditTriggers(QTableWidget.EditTrigger.NoEditTriggers)
        self.profile_table.setShowGrid(False)
        self.profile_table.cellDoubleClicked.connect(lambda *_: self.edit_profile())
        layout.addWidget(self.profile_table, 1)
        note, col = panel()
        col.addWidget(label("规则启用前检查", "section"))
        col.addWidget(label("请先手动保存目标文件，并确认应用内的保存快捷键。自动模式只检查可观测的通用状态；音乐和剪辑预设采用「仅提醒」。双击应用可修改。", "muted", True))
        layout.addWidget(note)

    def build_events(self):
        layout = self.page("活动记录", "区分观察、提醒和保存请求。发送快捷键不代表文件已写入磁盘。")
        row = QHBoxLayout()
        row.addWidget(label("本次运行", "section"))
        row.addStretch()
        row.addWidget(button("打开日志文件夹", self.open_data))
        row.addWidget(button("清空本次视图", self.clear_event_view))
        layout.addLayout(row)
        self.event_table = QTableWidget(0, 4)
        self.event_table.setHorizontalHeaderLabels(["时间", "类型", "应用", "说明"])
        self.event_table.horizontalHeader().setSectionResizeMode(3, QHeaderView.ResizeMode.Stretch)
        self.event_table.setColumnWidth(0, 90)
        self.event_table.setColumnWidth(1, 95)
        self.event_table.setColumnWidth(2, 130)
        self.event_table.verticalHeader().hide()
        self.event_table.setEditTriggers(QTableWidget.EditTrigger.NoEditTriggers)
        self.event_table.setSelectionBehavior(QTableWidget.SelectionBehavior.SelectRows)
        self.event_table.setWordWrap(True)
        self.event_table.setShowGrid(False)
        layout.addWidget(self.event_table, 1)
        layout.addWidget(label("历史日志保留在本地；不包含文档标题、文件内容或键盘输入文本。", "muted", True))

    def build_preferences(self):
        layout = self.page("设置", "调整保存快捷键和显示偏好。")
        card, col = panel()
        col.addWidget(label("保存快捷键", "section"))
        form = QFormLayout()
        form.setSpacing(14)
        self.global_style = style_combo(self.backend.platform)
        self.global_style.setCurrentIndex(self.global_style.findData(self.settings.style))
        self.global_custom = ShortcutInput(self.settings.custom, self.backend.platform)
        row = QHBoxLayout()
        row.addWidget(self.global_custom, 1)
        self.global_record = button("录制", self.global_custom.record)
        row.addWidget(self.global_record)
        form.addRow("快捷键方案", self.global_style)
        form.addRow("自定义组合键", row)
        col.addLayout(form)
        self.global_style.currentIndexChanged.connect(self.update_global_custom)
        self.update_global_custom()
        col.addWidget(label("自动：Windows 使用 Ctrl+S，macOS 使用 ⌘+S。\n切换只改变发送的组合键，不会修改创作软件本身的快捷键。", "muted", True))
        col.addWidget(button("保存快捷键", self.save_preferences, True), 0, Qt.AlignmentFlag.AlignLeft)
        layout.addWidget(card)
        appearance, appearance_layout = panel()
        appearance_layout.addWidget(label("外观", "section"))
        appearance_layout.addWidget(label("设置界面透明效果与动态效果。", "muted", True))
        self.reduce_transparency = QCheckBox("减少透明效果")
        self.reduce_transparency.setChecked(self.appearance.reduced)
        self.reduce_transparency.setToolTip("将导航与顶部栏切换为不透明表面，立即生效。")
        self.reduce_transparency.toggled.connect(self.change_appearance)
        appearance_layout.addWidget(self.reduce_transparency)
        self.reduce_motion = QCheckBox("减少动态效果")
        self.reduce_motion.setChecked(self.appearance.reduced_motion)
        self.reduce_motion.setToolTip("关闭页面、导航与提示的动画，操作反馈仍会显示。")
        self.reduce_motion.toggled.connect(self.change_appearance)
        appearance_layout.addWidget(self.reduce_motion)
        self.appearance_notice = label(self.appearance.warning or "更改立即生效，自动保存。", "muted", True)
        appearance_layout.addWidget(self.appearance_notice)
        layout.addWidget(appearance)
        local, local_layout = panel()
        local_layout.addWidget(label("后台运行", "section"))
        local_layout.addWidget(label("关闭窗口后仍在后台运行，点击 Dock 图标重新打开。按 ⌘ Q 退出工具箱。每次启动先进入观察模式。" if self.is_mac else "每次启动先进入观察模式。关闭窗口后可在托盘运行；从托盘选择「退出」即可停止。", "muted", True))
        local_layout.addWidget(button("打开数据文件夹", self.open_data), 0, Qt.AlignmentFlag.AlignLeft)
        if self.backend.platform == "darwin":
            local_layout.addWidget(button("打开 macOS 辅助功能设置", lambda: QDesktopServices.openUrl(QUrl("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"))))
            local_layout.addWidget(button("打开 macOS 输入监控设置", lambda: QDesktopServices.openUrl(QUrl("x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent"))))
        layout.addWidget(local)
        layout.addStretch()

    def change_appearance(self, _=None):
        reduced = self.reduce_transparency.isChecked()
        reduced_motion = self.reduce_motion.isChecked()
        for component in (self.pages, self.nav_motion, self.feedback_toast):
            component.set_reduced_motion(reduced_motion)
        for surface in (self.canvas, self.sidebar_material, self.top_material):
            surface.reduced = reduced
            surface.update()
        try:
            saved = self.appearance.save(reduced, reduced_motion)
            self.appearance_notice.setText("外观已保存。" if saved else self.appearance.warning)
        except OSError:
            self.appearance_notice.setText("已应用到本次窗口，但未能保存。请检查数据目录的写入权限。")

    def update_global_custom(self):
        active = self.global_style.currentData() == "custom"
        self.global_custom.setEnabled(active)
        self.global_record.setEnabled(active)

    def make_tray(self):
        self.tray = QSystemTrayIcon(app_icon(), self)
        self.tray.setToolTip("创作工具箱 · 观察模式")
        menu = QMenu(self)
        menu.addAction("打开工具箱", self.show_main)
        menu.addAction("悬浮色卡", self.open_floating_palette)
        self.tray_pause = menu.addAction("暂停保护", self.toggle_pause)
        menu.addAction("切回观察模式", self.disarm)
        menu.addSeparator()
        menu.addAction("退出", self.quit_app)
        self.tray.setContextMenu(menu)
        self.tray.activated.connect(lambda reason: self.show_main() if reason in (QSystemTrayIcon.ActivationReason.Trigger, QSystemTrayIcon.ActivationReason.DoubleClick) else None)
        if QSystemTrayIcon.isSystemTrayAvailable():
            self.tray.show()

    def mark_route(self, route, title):
        if route != "help":
            self.help_topic = {"home": "start", "library": "library", "tools": "start"}.get(route, route)
        for nav in self.tool_nav.values():
            nav.setChecked(False)
        for key, nav in self.nav.items():
            nav.setChecked(key == route)
            if key != route and nav.hasFocus():
                nav.clearFocus()
        self.nav_motion.select(self.nav[route])
        self.protection_tabs.setVisible(route == "protection")
        self.breadcrumb.setText(("工作台" if title == "首页" else title) if self.is_mac else "工作空间  /  " + title)

    def navigate(self, route):
        if self.backup_busy:
            return
        if route == "help":
            self.open_help("start")
        elif route == "protection":
            self.open_tool("protection")
        elif route == "projects":
            self.open_tool("projects")
        elif route == "settings":
            self.switch_page(3)
        elif route in self.entry_pages:
            self.entry_pages[route].refresh()
            if route == "library":
                self.resource_search.refresh()
            self.pages.setCurrentWidget(self.entry_pages[route])
            self.mark_route(route, {"home": "首页", "library": "资源库", "tools": "工具"}[route])

    def ensure_tool(self, tool_id):
        if tool_id == "protection":
            return self.pages.widget(0)
        if tool_id not in self.tool_pages:
            page = TOOL_BY_ID[tool_id].factory(self.store.root)
            self.pages.addWidget(page)
            self.tool_pages[tool_id] = page
            if hasattr(page, "feedback"):
                page.feedback.connect(self.feedback_toast.show_message)
            if tool_id == "projects":
                page.image_requested.connect(lambda reference: self.open_resource(dict(kind="assets", reference=reference)))
            elif tool_id == "assets":
                page.palette_provider = lambda: self.palette_page.model
                page.palette_requested.connect(lambda: self.open_tool("palettes"))
            elif tool_id == "palettes":
                page.source_requested.connect(self.open_asset_source)
        return self.tool_pages[tool_id]

    @property
    def palette_page(self):
        return self.ensure_tool("palettes")

    @property
    def font_page(self):
        return self.ensure_tool("fonts")

    def open_tool(self, tool_id):
        if self.backup_busy:
            return
        if tool_id not in TOOL_BY_ID:
            return
        try:
            page = self.ensure_tool(tool_id)
        except Exception as exc:
            QMessageBox.warning(self, "工具暂未打开",
                                f"{TOOL_BY_ID[tool_id].name}加载失败（{type(exc).__name__}）。可重试或先使用其他工具。")
            return
        self.pages.setCurrentWidget(page)
        tool = TOOL_BY_ID[tool_id]
        self.mark_route(tool.area, tool.name)
        self.help_topic = tool_id
        if tool_id in self.tool_nav:
            for nav in self.nav.values():
                nav.setChecked(False)
            self.tool_nav[tool_id].setChecked(True)
            self.nav_motion.select(self.tool_nav[tool_id])
        if tool_id == "protection":
            self.select_protection_tab(0)
        self.remember_tool(tool_id)

    def open_resource(self, result):
        from .resources_search import fingerprint
        try:
            kind, reference = result['kind'], result['reference']
            page = self.ensure_tool(kind)
            if kind == 'assets':
                if not page.show_source(reference):
                    return
            elif kind == 'palettes':
                palettes = page.model.library['palettes']
                index = reference['index']
                if not (0 <= index < len(palettes) and fingerprint(palettes[index]) == reference['fingerprint']):
                    matches = [i for i, palette in enumerate(palettes) if fingerprint(palette) == reference['fingerprint']]
                    if len(matches) != 1:
                        raise ValueError('色板已更改，请重新搜索')
                    index = matches[0]
                if not page.model.set_preferences(selected=index):
                    raise ValueError('未能选中色板，请检查色板页的保存提示')
            elif kind == 'fonts':
                page.show_family(reference)
            elif kind == 'projects':
                if not page.open_project(reference):
                    return
            self.open_tool(kind)
        except Exception as exc:
            QMessageBox.warning(self, '资料暂未打开', str(exc))

    def open_help(self, topic=None):
        if self.help_page is None:
            from .help_ui import HelpPage
            self.help_page = HelpPage()
            self.help_page.open_requested.connect(self.open_tool)
            self.help_page.home_requested.connect(lambda: self.navigate("home"))
            self.pages.addWidget(self.help_page)
        selected_topic = topic or (self.help_page.current_topic.id if self.pages.currentWidget() is self.help_page and self.help_page.current_topic else self.help_topic)
        self.help_page.show_topic(selected_topic)
        self.pages.setCurrentWidget(self.help_page)
        self.mark_route("help", "帮助")

    def open_asset_source(self, source):
        if not source:
            return
        try:
            page = self.ensure_tool("assets")
            if page.show_source(source):
                self.open_tool("assets")
        except Exception as exc:
            self.palette_page.status.setText("无法查看来源：" + str(exc))

    def refresh_entries(self):
        for page in self.entry_pages.values():
            page.refresh()
        if self.workspace.warning:
            self.footer.setText(self.workspace.warning)
            self._workspace_footer = self.workspace.warning
        elif self.footer.text() == getattr(self, "_workspace_footer", None):
            self.footer.setText("资料保存在本机 · F1 查看帮助")
            self._workspace_footer = None

    def remember_tool(self, tool_id):
        if not self.workspace.read_only:
            try:
                self.workspace.record_open(tool_id)
                self.workspace.warning = ""
            except (OSError, ValueError) as exc:
                self.workspace.warning = f"最近使用未保存：{exc}。工具仍可使用。"
        self.refresh_entries()

    def toggle_tool_favorite(self, tool_id):
        try:
            self.workspace.toggle_favorite(tool_id)
            self.workspace.warning = ""
            favorite = tool_id in self.workspace.data["favorites"]
            self.feedback_toast.show_message("已加入常用工具" if favorite else "已取消收藏")
        except (OSError, ValueError) as exc:
            self.workspace.warning = f"收藏未保存：{exc}"
        self.refresh_entries()

    def open_floating_palette(self):
        if self.backup_busy:
            return
        try:
            self.palette_page.open_floating()
        except Exception as exc:
            QMessageBox.warning(self, "悬浮色卡暂未打开", f"加载失败：{type(exc).__name__}。请稍后重试。")
            return
        self.remember_tool("palettes")

    def select_protection_tab(self, index):
        for i, action in enumerate(self.protection_nav):
            action.setChecked(i == index)

    def switch_page(self, index):
        # Preserve the previous internal route API for capture tools and integrations.
        if index in (4, 5, 6):
            self.open_tool({4: "palettes", 5: "calculators", 6: "fonts"}[index])
        elif index in (0, 1, 2, 3):
            self.pages.setCurrentIndex(index)
            self.mark_route("settings" if index == 3 else "protection",
                            ("保护状态", "应用规则", "活动记录", "设置")[index])
            self.select_protection_tab(index)

    def show_main(self):
        if self.isMinimized():
            self.showNormal()
        else:
            self.show()
        self.raise_()
        self.activateWindow()

    def closeEvent(self, event):
        if self.is_mac and hasattr(self, "mac_desktop"):
            self.mac_desktop.save_geometry()
        if not self.quitting and (self.is_mac or self.tray.isVisible()):
            self.hide()
            event.ignore()
        else:
            if not self.quitting:
                self.quit_app()
            if self.quitting:
                event.accept()
            else:
                event.ignore()

    def quit_app(self):
        if self.backup_busy:
            return
        projects = self.tool_pages.get("projects")
        if not self.quitting and projects and not projects.confirm_details():
            return
        assets = self.tool_pages.get("assets")
        if not self.quitting and assets and not assets.can_exit():
            return
        self.quitting = True
        self.controller.disarm()
        if self.is_mac:
            self.mac_desktop.shutdown()
        self.resource_search.shutdown()
        self.timer.stop()
        self.pages.finish_transition()
        self.nav_motion.stop()
        self.feedback_toast.stop()
        if assets:
            assets.shutdown()
        if "palettes" in self.tool_pages:
            self.tool_pages["palettes"].close_floating()
        if "fonts" in self.tool_pages:
            self.tool_pages["fonts"].flush_preferences()
        if getattr(self, "capture_timer", None) is not None:
            self.capture_timer.stop()
        self.tray.hide()
        QApplication.instance().quit()

    def disarm(self):
        self.controller.disarm()
        self.update_mode()

    def toggle_automatic(self):
        if self.backup_busy:
            return
        if not self.protection_available:
            return
        if self.controller.automatic:
            self.disarm()
            self.on_event(Event("system", "工具箱", "已切回观察模式"))
            return
        if not any(p.enabled for p in self.settings.profiles):
            QMessageBox.information(self, "先添加应用", "请先在应用规则中启用至少一个应用。")
            self.switch_page(1)
            return
        result = QMessageBox.question(self, "开启本次自动保存", "工具箱将向已启用的前台应用发送保存快捷键。\n\n请先手动保存文件，并确认保存快捷键正确。当前版本不能判断录音、渲染、全部编辑状态或保存结果；这些场景请使用「仅提醒」或暂停。\n\n开启后仍可随时暂停，每次重新启动会回到观察模式。",
                                      QMessageBox.StandardButton.Yes | QMessageBox.StandardButton.Cancel,
                                      QMessageBox.StandardButton.Cancel)
        if result != QMessageBox.StandardButton.Yes:
            return
        try:
            self.controller.arm()
        except (OSError, ValueError) as exc:
            QMessageBox.warning(self, "暂时无法开启自动保存", str(exc))
            return
        self.update_mode()
        self.on_event(Event("system", "工具箱", "已开启本次自动保存；所有间隔重新计时"))

    def toggle_pause(self):
        if not self.protection_available:
            return
        self.controller.paused = not self.controller.paused
        self.controller.restart()
        self.update_mode()
        self.on_event(Event("system", "工具箱", "保护已暂停" if self.controller.paused else "已恢复，间隔重新计时"))

    def restart(self):
        if not self.protection_available:
            return
        self.controller.restart()
        self.on_event(Event("system", "工具箱", "已清除本次失败状态并重新计时"))

    def update_mode(self):
        for control in (self.arm_button, self.pause_button, self.restart_button, self.capture_button, self.tray_pause):
            control.setEnabled(self.protection_available)
        if not self.protection_available:
            self.mode_badge.setText("●  保护不可用 · 查看原因")
            self.hero_title.setText("其他工具仍可正常使用")
            self.hero_description.setText(self.protection_reason)
            self.tray.setToolTip("创作工具箱 · 创作保护暂不可用")
            return
        auto, paused = self.controller.automatic, self.controller.paused
        self.mode_badge.setText("●  已暂停" if paused else ("●  自动模式" if auto else "●  观察模式"))
        self.hero_title.setText("自动保护已启用" if auto else "观察模式")
        self.hero_description.setText("仅在已启用应用中等待输入停顿；需要时可暂停或切回观察。" if auto else "观察模式只显示何时满足规则，不会向其他应用发送按键。")
        self.arm_button.setText("切回观察模式" if auto else "开启自动保存")
        self.pause_button.setText("恢复" if paused else "暂停")
        self.tray_pause.setText("恢复保护" if paused else "暂停保护")
        self.tray.setToolTip("创作工具箱 · " + self.mode_badge.text()[3:])

    def on_event(self, event: Event):
        now = datetime.now().strftime("%H:%M:%S")
        self.events.append((now, event))
        self.events = self.events[-200:]
        row = self.event_table.rowCount()
        self.event_table.insertRow(row)
        kind = {"system": "系统", "observe": "观察", "request": "保存请求", "reminder": "提醒", "error": "需处理"}.get(event.kind, event.kind)
        for i, text in enumerate((now, kind, event.app, event.message)):
            self.event_table.setItem(row, i, QTableWidgetItem(text))
        self.event_table.resizeRowToContents(row)
        if row >= 200:
            self.event_table.removeRow(0)
        self.event_table.scrollToBottom()
        try:
            self.store.event(event.kind, event.app, event.message)
        except OSError:
            self.footer.setText("本地日志暂时无法写入；本次状态仍可在活动记录中查看。")
        if event.kind in ("reminder", "error") and self.controller.automatic:
            self.tray.showMessage(event.app, event.message, QSystemTrayIcon.MessageIcon.Information, 4500)

    def tick(self):
        try:
            snap, decision = self.controller.tick()
            self.idle_metric.setText(f"{min(int(snap.idle), 9999)}s")
            self.request_metric.setText(str(self.controller.requests))
            self.observe_metric.setText(str(self.controller.observations))
            target = snap.target
            self.live_app.setText(target.name if target else "等待前台应用")
            title = target.title if target else "窗口不可用时，不会执行保存"
            self.live_title.setText(self.live_title.fontMetrics().elidedText(title, Qt.TextElideMode.ElideMiddle, 710))
            self.live_title.setToolTip(title)
            self.live_state.setText(decision.message + (f" · {decision.remaining} 秒" if decision.remaining else ""))
            profile = next((p for p in self.settings.profiles if p.id == decision.profile_id), None)
            if profile:
                style = self.settings.style if profile.style == "inherit" else profile.style
                custom = self.settings.custom if profile.style == "inherit" else profile.custom
                shortcut = resolve_shortcut(style, custom, self.backend.platform).text()
                self.live_shortcut.setText(f"{profile.name}  /  {shortcut}  /  {'仅提醒' if profile.reminder_only else '通用模式 · 保存结果未确认'}")
            else:
                self.live_shortcut.setText("添加并启用应用规则后，可查看对应的保存配置。")
            if snap.permission:
                self.live_shortcut.setText(snap.permission)
        except Exception as exc:
            self.controller.paused = True
            self.update_mode()
            self.live_state.setText("状态检测异常，已暂停。请重新启动或检查系统权限。")
            if not getattr(self, "_reported_capture_error", False):
                self._reported_capture_error = True
                self.on_event(Event("error", "状态检测", f"检测失败：{type(exc).__name__}"))

    def selected_profile(self):
        row = self.profile_table.currentRow()
        return self.settings.profiles[row] if 0 <= row < len(self.settings.profiles) else None

    def commit_settings(self, profiles=None, style=None, custom=None):
        candidate = Settings(profiles if profiles is not None else self.settings.profiles,
                             style if style is not None else self.settings.style,
                             custom if custom is not None else self.settings.custom)
        try:
            self.store.save(candidate)
        except (OSError, ValueError) as exc:
            self.feedback_toast.stop()
            QMessageBox.warning(self, "设置未保存", str(exc))
            return False
        self.settings = candidate
        self.controller.settings = candidate
        self.disarm()
        self.refresh_profiles()
        self.on_event(Event("system", "设置", "设置已保存；切回观察模式以检查新规则"))
        self.feedback_toast.show_message("设置已保存 · 已切回观察模式")
        return True

    def add_profile(self, checked=False, seed=None):
        dialog = ProfileDialog(self.backend.platform, seed, self)
        if dialog.exec() == QDialog.DialogCode.Accepted:
            profile = dialog.result_profile
            duplicates = [p for p in self.settings.profiles if p.platform == profile.platform and p.identity.casefold() == profile.identity.casefold()]
            if duplicates:
                QMessageBox.information(self, "应用已存在", "此程序已经有规则，请编辑现有规则。")
                return
            self.commit_settings([*self.settings.profiles, profile])

    def edit_profile(self):
        existing = self.selected_profile()
        if not existing:
            return
        dialog = ProfileDialog(self.backend.platform, existing, self)
        if dialog.exec() == QDialog.DialogCode.Accepted:
            self.commit_settings([dialog.result_profile if p.id == existing.id else p for p in self.settings.profiles])

    def flip_profile(self):
        existing = self.selected_profile()
        if existing:
            self.commit_settings([replace(p, enabled=not p.enabled) if p.id == existing.id else p for p in self.settings.profiles])

    def remove_profile(self):
        existing = self.selected_profile()
        if existing:
            self.commit_settings([p for p in self.settings.profiles if p.id != existing.id])

    def refresh_profiles(self):
        self.profile_table.setRowCount(len(self.settings.profiles))
        for row, profile in enumerate(self.settings.profiles):
            style = self.settings.style if profile.style == "inherit" else profile.style
            custom = self.settings.custom if profile.style == "inherit" else profile.custom
            try:
                shortcut = resolve_shortcut(style, custom, self.backend.platform).text()
            except ValueError:
                shortcut = "需配置"
            values = (profile.name, "已启用" if profile.enabled else "未启用", shortcut,
                      f"{profile.interval}s / {profile.idle}s", "仅提醒" if profile.reminder_only else "通用")
            for col, value in enumerate(values):
                item = QTableWidgetItem(value)
                item.setToolTip(profile.identity if col == 0 else value)
                self.profile_table.setItem(row, col, item)
            self.profile_table.setRowHeight(row, 62)
        if self.settings.profiles:
            self.profile_table.selectRow(0)
        self.profile_count.setText(f"{sum(p.enabled for p in self.settings.profiles)} 个应用已启用")

    def begin_capture(self):
        if not self.protection_available:
            return
        self.capture_seconds = 5
        self.capture_button.setEnabled(False)
        self.capture_button.setText("请切换到目标应用 · 5 秒")
        self.capture_timer = QTimer(self)
        self.capture_timer.setInterval(1000)
        self.capture_timer.timeout.connect(self.capture_countdown)
        self.capture_timer.start()

    def capture_countdown(self):
        self.capture_seconds -= 1
        if self.capture_seconds > 0:
            self.capture_button.setText(f"请切换到目标应用 · {self.capture_seconds} 秒")
            return
        self.capture_timer.stop()
        self.capture_timer.deleteLater()
        self.capture_timer = None
        self.capture_button.setEnabled(True)
        self.capture_button.setText("从前台应用添加")
        try:
            target = self.backend.capture().target
        except Exception:
            target = None
        self.show_main()
        if not target or target.pid == os.getpid():
            QMessageBox.information(self, "未选中目标应用", "请再次点击，然后在 5 秒内切换到要保护的软件。")
            return
        seed = Profile(uuid.uuid4().hex, Path(target.name).stem, target.identity, self.backend.platform,
                       reminder_only=any(word in target.name.casefold() for word in ("cubase", "nuendo", "resolve", "premiere", "ableton", "live", "logic", "reaper", "fl64", "studio one")))
        self.add_profile(seed=seed)

    def save_preferences(self):
        self.commit_settings(style=self.global_style.currentData(), custom=self.global_custom.text().strip())

    def clear_event_view(self):
        self.event_table.setRowCount(0)
        self.events.clear()

    def open_data(self):
        self.store.root.mkdir(parents=True, exist_ok=True)
        QDesktopServices.openUrl(QUrl.fromLocalFile(str(self.store.root.resolve())))
