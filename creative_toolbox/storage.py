from __future__ import annotations

import json
import os
import sys
import tempfile
from dataclasses import asdict, dataclass, field
from pathlib import Path

from .core import Profile, resolve_shortcut

MAX_SETTINGS_BYTES = 8 * 1024**2


def data_directory() -> Path:
    if sys.platform == "darwin":
        return Path.home() / "Library" / "Application Support" / "CreativeToolbox"
    return Path(os.environ.get("LOCALAPPDATA", str(Path.home()))) / "CreativeToolbox"


def presets(platform: str) -> list[Profile]:
    rows = [("photoshop", "Photoshop", "Photoshop.exe", "com.adobe.Photoshop", False),
            ("blender", "Blender", "blender.exe", "org.blenderfoundation.blender", False),
            ("resolve", "DaVinci Resolve", "Resolve.exe", "com.blackmagic-design.DaVinciResolve", True),
            ("cubase", "Cubase", "Cubase15.exe", "com.steinberg.cubase15", True)]
    return [Profile(i, n, mac if platform == "darwin" else win, platform,
                    enabled=False, reminder_only=reminder,
                    custom="Cmd+S" if platform == "darwin" else "Ctrl+S") for i, n, win, mac, reminder in rows]


@dataclass
class Settings:
    profiles: list[Profile] = field(default_factory=list)
    style: str = "auto"
    custom: str = "Ctrl+S"


def read_settings(path: Path, platform: str) -> Settings:
    with path.open("rb") as source:
        content = source.read(MAX_SETTINGS_BYTES + 1)
    if len(content) > MAX_SETTINGS_BYTES:
        raise ValueError("规则文件超过 8 MiB")
    raw = json.loads(content)
    if not isinstance(raw, dict) or type(raw.get("schema")) is not int or raw["schema"] != 1:
        raise ValueError("不支持的配置版本")
    if not isinstance(raw.get("profiles"), list):
        raise ValueError("缺少应用规则列表")
    profiles = [Profile(**p) for p in raw["profiles"]]
    settings = Settings(profiles, raw["style"], raw["custom"])
    validate_settings(settings, platform)
    return settings


def validate_settings(settings: Settings, platform: str):
    if not isinstance(settings.style, str) or not isinstance(settings.custom, str):
        raise ValueError("全局快捷键无效")
    for profile in settings.profiles:
        profile.validate()
    if len({p.id for p in settings.profiles}) != len(settings.profiles):
        raise ValueError("应用标识重复")
    resolve_shortcut(settings.style, settings.custom, platform)


def write_settings(path: Path, settings: Settings, platform: str):
    validate_settings(settings, platform)
    content = json.dumps({"schema": 1, **asdict(settings)}, ensure_ascii=False, indent=2).encode("utf-8")
    if len(content) > MAX_SETTINGS_BYTES:
        raise ValueError("规则文件超过 8 MiB")
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, name = tempfile.mkstemp(dir=path.parent, suffix=".tmp")
    try:
        with os.fdopen(fd, "wb") as stream:
            stream.write(content)
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(name, path)
    finally:
        Path(name).unlink(missing_ok=True)


class Store:
    def __init__(self, root: Path, platform: str) -> None:
        self.root, self.platform = root, platform
        self.path = root / "settings.json"
        self.warning = ""

    def load(self) -> Settings:
        if not self.path.exists():
            return Settings(presets(self.platform), custom="Cmd+S" if self.platform == "darwin" else "Ctrl+S")
        try:
            return read_settings(self.path, self.platform)
        except (ValueError, KeyError, TypeError, OSError, RecursionError) as exc:
            self.warning = f"配置未载入：{exc}。原文件保留，保存设置后将替换。"
            return Settings(presets(self.platform), custom="Cmd+S" if self.platform == "darwin" else "Ctrl+S")

    def save(self, settings: Settings) -> None:
        write_settings(self.path, settings, self.platform)

    def event(self, kind: str, app: str, message: str) -> None:
        """Bounded local metadata only; never persist window titles or keystrokes."""
        from datetime import datetime
        self.root.mkdir(parents=True, exist_ok=True)
        path = self.root / "events.jsonl"
        if path.exists() and path.stat().st_size > 512_000:
            os.replace(path, self.root / "events.previous.jsonl")
        with path.open("a", encoding="utf-8") as stream:
            stream.write(json.dumps({"time": datetime.now().isoformat(timespec="seconds"),
                                     "kind": kind, "app": app, "message": message},
                                    ensure_ascii=False) + "\n")
