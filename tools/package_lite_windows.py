"""Build and verify the standalone Windows autosave ZIP."""
from __future__ import annotations

import argparse
import hashlib
from importlib import metadata
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
from zipfile import ZIP_DEFLATED, ZipFile


ROOT = Path(__file__).resolve().parents[1]
APP = "CreativeAutosave"
EXE = APP + ".exe"
SOURCE_FILES = (
    "LICENSE", "requirements-build.txt", "run_lite.py", "docs/AUTOSAVE_LITE.md", "docs/AUTOSAVE_LITE_HANDOFF.md",
    "assets/toolbox.ico", "creative_toolbox/resources/toolbox-32.png",
    "creative_toolbox/resources/toolbox-48.png", "creative_toolbox/resources/toolbox-64.png",
    "creative_toolbox/__init__.py", "creative_toolbox/core.py", "creative_toolbox/controller.py",
    "creative_toolbox/storage.py", "creative_toolbox/session_lock.py", "creative_toolbox/lite.py",
    "creative_toolbox/lite_tray.py", "creative_toolbox/lite_style.py",
    "creative_toolbox/platforms/__init__.py", "creative_toolbox/platforms/windows.py",
    "creative_toolbox/platforms/macos.py", "creative_toolbox/platforms/unavailable.py",
    "tests/__init__.py", "tests/test_autosave_lite.py", "tests/test_safety.py",
    "tools/package_lite_windows.py", "tools/check_lite_windows.py", "tools/windows_smoke.py",
    "tools/soak_protection.py",
)


def copy_notices(folder: Path):
    docs = folder / "docs"
    docs.mkdir()
    for name in ("AUTOSAVE_LITE.md", "AUTOSAVE_LITE_HANDOFF.md"):
        shutil.copy2(ROOT / "docs" / name, docs / name)
    (folder / "开始使用.txt").write_text(
        "运行 CreativeAutosave.exe。\n使用说明：docs/AUTOSAVE_LITE.md\n开发交接：docs/AUTOSAVE_LITE_HANDOFF.md\n",
        encoding="utf-8-sig")
    shutil.copy2(ROOT / "LICENSE", folder / "LICENSE")
    notices = folder / "third-party-licenses"
    notices.mkdir()
    # The Windows CPython distribution's license includes the bundled Tcl/Tk terms.
    shutil.copy2(Path(sys.base_prefix) / "LICENSE.txt", notices / "Python-and-TclTk.txt")
    pyinstaller = metadata.distribution("PyInstaller")
    for entry in pyinstaller.files or ():
        if "license" in entry.name.lower() and any(part.endswith(".dist-info") for part in entry.parts):
            shutil.copy2(pyinstaller.locate_file(entry), notices / ("PyInstaller-" + entry.name))
    (notices / "versions.txt").write_text(
        f"Python {sys.version.split()[0]}\nPyInstaller {pyinstaller.version}\n", encoding="utf-8")


def source_archive(zipped: Path, extracted: Path):
    with ZipFile(zipped, "w", ZIP_DEFLATED, compresslevel=6) as bundle:
        for name in SOURCE_FILES:
            bundle.write(ROOT / name, "CreativeAutosaveLite-source/" + name)
    with ZipFile(zipped) as bundle:
        if failed := bundle.testzip():
            raise RuntimeError(f"Source ZIP CRC failed: {failed}")
        bundle.extractall(extracted)
    # Run from the extracted copy using the test suite's own import paths.
    tests = [sys.executable, "-m", "unittest", "tests.test_autosave_lite", "tests.test_safety", "-q"]
    subprocess.run(tests, cwd=extracted / "CreativeAutosaveLite-source", timeout=120, check=True)
    with zipped.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if sys.platform != "win32" or struct.calcsize("P") != 8:
        parser.error("Use a 64-bit Windows Python environment with Tcl/Tk and PyInstaller.")
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    runtime = ROOT / ".runtime" / "lite-package"
    runtime.mkdir(parents=True, exist_ok=True)
    archive = output / "CreativeAutosaveLite-Windows-x64.zip"
    sources = output / "CreativeAutosaveLite-source.zip"

    with TemporaryDirectory(dir=runtime) as temp_name, TemporaryDirectory(dir=output) as staging_name:
        temp, staging = Path(temp_name), Path(staging_name)
        folder = temp / "dist" / APP
        env = dict(os.environ, PYINSTALLER_CONFIG_DIR=str(temp / "cache"))
        command = [
            sys.executable, "-m", "PyInstaller", "--noconfirm", "--clean", "--windowed",
            "--name", APP, "--workpath", str(temp / "work"), "--distpath", str(temp / "dist"),
            "--specpath", str(temp), "--paths", str(ROOT), "--exclude-module", "PySide6",
            "--add-data", str(ROOT / "creative_toolbox/resources/toolbox-32.png") + ":creative_toolbox/resources",
            "--add-data", str(ROOT / "creative_toolbox/resources/toolbox-48.png") + ":creative_toolbox/resources",
            "--add-data", str(ROOT / "creative_toolbox/resources/toolbox-64.png") + ":creative_toolbox/resources",
            "--add-data", str(ROOT / "assets/toolbox.ico") + ":assets",
            "--icon", str(ROOT / "assets/toolbox.ico"), str(ROOT / "run_lite.py"),
        ]
        with (runtime / "build.log").open("w", encoding="utf-8") as log:
            subprocess.run(command, cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT, check=True)
        copy_notices(folder)
        zipped = staging / archive.name
        with ZipFile(zipped, "w", ZIP_DEFLATED, compresslevel=6) as bundle:
            for path in sorted(folder.rglob("*")):
                if path.is_file():
                    bundle.write(path, path.relative_to(folder.parent))
        with ZipFile(zipped) as bundle:
            if failed := bundle.testzip():
                raise RuntimeError(f"ZIP CRC failed: {failed}")
            names = bundle.namelist()
            if any("pyside6" in name.casefold() or "/resources/packs/" in name for name in names):
                raise RuntimeError("The standalone package contains full edition dependencies.")
            bundle.extractall(temp / "extracted")

        exe = temp / "extracted" / APP / EXE
        isolated = temp / "sample-data"
        unrelated_cwd = temp / "launcher"
        unrelated_cwd.mkdir()
        smoke = subprocess.run([str(exe), "--data-dir", str(isolated), "--quit-after", "3"],
                               cwd=unrelated_cwd, timeout=90, check=True)
        events = [json.loads(line) for line in (isolated / "events.jsonl").read_text(encoding="utf-8").splitlines()]
        if len(events) != 1 or events[0]["message"] != "启动观察模式":
            raise RuntimeError("The extracted Lite edition did not start in observation mode.")
        with zipped.open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        result = dict(archive=archive.name, bytes=zipped.stat().st_size, sha256=digest, zip_files=len(names),
                      crc="passed", extracted_startup_exit_code=smoke.returncode,
                      extracted_startup_state=events[0]["message"])
        source_zip = staging / sources.name
        source_digest = source_archive(source_zip, temp / "source-check")
        result.update(source_archive=sources.name, source_bytes=source_zip.stat().st_size, source_sha256=source_digest,
                      source_extracted_tests="passed")
        os.replace(zipped, archive)
        os.replace(source_zip, sources)
    (output / "lite-package.json").write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    (output / "CreativeAutosaveLite-SHA256.txt").write_text(
        f"{digest}  {archive.name}\n{source_digest}  {sources.name}\n", encoding="ascii")
    print(json.dumps(result, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
