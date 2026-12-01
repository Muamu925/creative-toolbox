"""Drive the shared save controller at desktop cadence using an isolated editor."""
from __future__ import annotations

import argparse
from dataclasses import replace
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from creative_toolbox.controller import Controller
from creative_toolbox.core import Profile, Snapshot, Target
from creative_toolbox.storage import Settings


class TestEditor:
    platform = "win32"

    def __init__(self):
        self.target = Target("session-test.exe", "Session test", os.getpid() + 1, "test-window", "scratch")
        self.input_token = 0
        self.idle = 0
        self.saves = 0

    def capture(self):
        return Snapshot(self.target, self.idle, self.input_token)

    def send(self, expected, shortcut, idle):
        assert expected == self.capture() and self.idle >= idle and shortcut.text() == "Ctrl+S"
        self.input_token += 1
        self.saves += 1
        return True, "isolated acknowledgment"


def stamp():
    return datetime.now(timezone.utc).isoformat(timespec="seconds")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--minutes", type=float, default=300)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    editor = TestEditor()
    profile = Profile("test", "Temporary editor", editor.target.identity, editor.platform, interval=10, idle=2)
    controller = Controller(editor, Settings([profile]))
    started, started_utc = time.monotonic(), stamp()
    cycle = -1
    checks = 0
    totals = {mode: 0 for mode in ("observe", "automatic", "pause", "reminder")}
    outcome = "running"
    reason = ""
    try:
        while time.monotonic() - started < args.minutes * 60:
            elapsed = time.monotonic() - started
            current_cycle = int(elapsed // 18)
            if current_cycle != cycle:
                if cycle >= 0:
                    assert editor.saves - initial_saves == int(mode == "automatic"), (cycle, mode, decision.code)
                    assert controller.observations - observations == int(mode == "observe"), (cycle, mode)
                    if mode == "reminder":
                        assert reminded, cycle
                    totals[mode] += 1
                cycle = current_cycle
                mode = tuple(totals)[cycle % 4]
                initial_saves, observations, reminded = editor.saves, controller.observations, False
                controller.settings.profiles = [replace(profile, reminder_only=mode == "reminder")]
                controller.automatic = mode in ("automatic", "reminder")
                controller.paused = mode == "pause"
                controller.restart()
                editor.input_token += 1
            editor.idle = elapsed % 18
            _, decision = controller.tick()
            reminded |= decision.code == "reminded"
            checks += 1
            if checks % 30 == 1:
                write_report(args.output, started_utc, started, outcome, reason, checks, totals, editor.saves)
            time.sleep(.5)
        outcome = "passed"
    except BaseException as exc:
        outcome, reason = "interrupted" if isinstance(exc, KeyboardInterrupt) else "failed", repr(exc)
        raise
    finally:
        write_report(args.output, started_utc, started, outcome, reason, checks, totals, editor.saves)


def write_report(path, start, clock, outcome, reason, checks, totals, saves):
    data = dict(start_utc=start, latest_utc=stamp(), elapsed_seconds=round(time.monotonic() - clock, 1),
                status=outcome, reason=reason, ticks=checks, completed_cycles=totals,
                isolated_save_acknowledgments=saves)
    temporary = path.with_suffix(".tmp")
    temporary.write_text(json.dumps(data, indent=2), encoding="utf-8")
    os.replace(temporary, path)


if __name__ == "__main__":
    main()
