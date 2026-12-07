#!/usr/bin/env python3
"""
Build & test script for Creative Toolbox v2 Illustrator native extension (Phase 4 core).
- Compiles & runs pure C++17 core tests with clang++ (-Wall -Wextra -Werror).
- With --sanitize, also runs AddressSanitizer + UndefinedBehaviorSanitizer.
- With --probe-official-sample, probes building Adobe Illustrator 2026 SDK's official
  MenuPlay.xcodeproj in a strictly isolated build folder (never modifies .runtime/,
  never invokes sudo, never installs into Illustrator's Plug-ins directory).
"""

from __future__ import annotations

import argparse
import datetime
import shutil
import subprocess
import sys
from pathlib import Path


def run(cmd: list[str], cwd: Path | None = None) -> subprocess.CompletedProcess[str]:
    return subprocess.run(cmd, cwd=cwd, text=True, capture_output=True)


def run_cpp_tests(root: Path, sanitize: bool) -> list[str]:
    build_dir = root / "build" / "tests"
    build_dir.mkdir(parents=True, exist_ok=True)
    sources = [
        str(root / "Sources" / "TextMergeEngine.cpp"),
        str(root / "Sources" / "GlyphMatchScorer.cpp"),
        str(root / "Sources" / "VectorGlyphRasterizer.cpp"),
        str(root / "Sources" / "FontShelfBridge.cpp"),
        str(root / "Sources" / "HostPluginEntry.cpp"),
        str(root / "Tests" / "main.cpp"),
        str(root / "HostMac" / "AutosaveBridge.mm"),
        "-fobjc-arc", "-framework", "Foundation",
    ]

    notes: list[str] = []

    plain_bin = build_dir / "aip_core_tests"
    compile_cmd = [
        "clang++",
        "-std=c++17",
        "-Wall",
        "-Wextra",
        "-Werror",
        "-O2",
        *sources,
        "-o",
        str(plain_bin),
    ]
    res = run(compile_cmd)
    if res.returncode != 0:
        raise RuntimeError(f"clang++ 编译失败:\n{res.stderr}\n{res.stdout}")

    exec_res = run([str(plain_bin)])
    if exec_res.returncode != 0:
        raise RuntimeError(f"单元测试失败:\n{exec_res.stderr}\n{exec_res.stdout}")
    notes.append(f"- C++17 核心单测（`-O2 -Wall -Wextra -Werror`）：**通过**（{exec_res.stdout.strip()}）")
    print(exec_res.stdout.strip())

    if sanitize:
        san_bin = build_dir / "aip_core_tests_san"
        san_cmd = [
            "clang++",
            "-std=c++17",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-g",
            "-O1",
            "-fsanitize=address,undefined",
            "-fno-omit-frame-pointer",
            *sources,
            "-o",
            str(san_bin),
        ]
        sres = run(san_cmd)
        if sres.returncode != 0:
            raise RuntimeError(f"Sanitizer 编译失败:\n{sres.stderr}\n{sres.stdout}")
        sexec = run([str(san_bin)])
        if sexec.returncode != 0:
            raise RuntimeError(f"Sanitizer 运行失败:\n{sexec.stderr}\n{sexec.stdout}")
        notes.append(f"- ASan + UBSan 回归：**通过**（{sexec.stdout.strip()}）")
        print(f"[ASan+UBSan] {sexec.stdout.strip()}")

    return notes


def probe_official_sample(root: Path, repo_root: Path) -> list[str]:
    notes: list[str] = []
    sdk_root = repo_root / ".runtime" / "illustrator-sdk-2026"
    sample_proj = sdk_root / "samplecode" / "MenuPlay" / "MenuPlay.xcodeproj"
    if not sample_proj.exists():
        msg = f"- 官方 MenuPlay 探针：跳过（未找到 {sample_proj}）"
        notes.append(msg)
        print(msg)
        return notes

    xcode_ver = run(["xcodebuild", "-version"])
    if xcode_ver.returncode != 0:
        combined = (xcode_ver.stderr + "\n" + xcode_ver.stdout).strip()
        if "license" in combined.lower():
            msg = "- 官方 MenuPlay 探针：**待用户首次打开 Xcode 接受许可协议**（未调用 sudo）"
        else:
            msg = f"- 官方 MenuPlay 探针：xcodebuild 不可用（{combined.splitlines()[0] if combined else 'unknown'}）"
        notes.append(msg)
        print(msg)
        return notes

    ver_line = " / ".join(line.strip() for line in xcode_ver.stdout.splitlines() if line.strip())
    notes.append(f"- 本机 Xcode 版本：`{ver_line}`")

    out_dir = root / "build" / "menuplay-baseline"
    if out_dir.exists():
        shutil.rmtree(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)

    module_cache = out_dir / "module-cache"
    module_cache.mkdir(parents=True, exist_ok=True)
    # 严格将所有构建产物与模块缓存重定向到 v2/native-extensions/illustrator-aip/build/menuplay-baseline/，绝不污染 .runtime/
    build_cmd = [
        "xcodebuild",
        "-project",
        str(sample_proj),
        "-target",
        "MenuPlay",
        "-configuration",
        "Debug",
        f"SYMROOT={out_dir / 'sym'}",
        f"OBJROOT={out_dir / 'obj'}",
        f"DSTROOT={out_dir / 'dst'}",
        f"CONFIGURATION_BUILD_DIR={out_dir / 'products'}",
        f"CLANG_MODULE_CACHE_PATH={module_cache}",
        f"MODULE_CACHE_DIR={module_cache}",
        "CODE_SIGN_IDENTITY=-",
        "build",
    ]
    res = run(build_cmd)
    (out_dir / "xcodebuild.log").write_text(
        f"CMD: {' '.join(build_cmd)}\nEXIT: {res.returncode}\n\nSTDOUT:\n{res.stdout}\n\nSTDERR:\n{res.stderr}\n",
        encoding="utf-8",
    )

    if res.returncode != 0:
        combined = (res.stderr + "\n" + res.stdout)
        if "license" in combined.lower():
            msg = "- 官方 MenuPlay 基线构建：**需用户先打开 Xcode 接受许可协议**（日志已保存于 `build/menuplay-baseline/xcodebuild.log`）"
        else:
            tail = [ln.strip() for ln in combined.splitlines() if "error:" in ln.lower()][-3:]
            summary = " | ".join(tail) if tail else f"退出码 {res.returncode}"
            msg = f"- 官方 MenuPlay 基线构建：**未通过**（{summary}；完整日志见 `build/menuplay-baseline/xcodebuild.log`）"
        notes.append(msg)
        print(msg)
        return notes

    aips = list((out_dir / "products").rglob("*.aip"))
    if not aips:
        msg = "- 官方 MenuPlay 基线构建：xcodebuild 返回 0，但未在隔离产物目录中发现 `.aip` 包"
        notes.append(msg)
        print(msg)
        return notes

    aip = aips[0]
    macos_bins = list((aip / "Contents" / "MacOS").glob("*")) if (aip / "Contents" / "MacOS").is_dir() else []
    arch_info = ""
    if macos_bins:
        file_res = run(["file", str(macos_bins[0])])
        arch_info = file_res.stdout.strip()
    pipl_files = list(aip.rglob("*.pipl"))
    msg = (
        f"- 官方 MenuPlay 基线构建：**成功**（产物：`{aip.relative_to(root)}`，"
        f"PiPL 文件数：{len(pipl_files)}，二进制：`{arch_info}`；未写入系统 Illustrator 目录）"
    )
    notes.append(msg)
    print(msg)
    return notes


def build_ct_text_recovery_aip(root: Path, repo_root: Path) -> list[str]:
    notes: list[str] = []
    sdk_root = repo_root / ".runtime" / "illustrator-sdk-2026"
    if not (sdk_root / "illustratorapi").is_dir():
        raise RuntimeError(f"未找到 Illustrator 2026 SDK：{sdk_root}")

    sdk_path_res = run(["xcrun", "--sdk", "macosx", "--show-sdk-path"])
    if sdk_path_res.returncode != 0:
        raise RuntimeError(f"无法获取 macOS SDK 路径：{sdk_path_res.stderr}")
    macos_sdk = sdk_path_res.stdout.strip()

    clang_res = run(["xcrun", "--find", "clang++"])
    clang_bin = clang_res.stdout.strip() if clang_res.returncode == 0 else "clang++"

    work_dir = root / "build" / "ct-text-recovery"
    obj_dir = work_dir / "obj"
    bundle_dir = root / "build" / "products" / "CTTextRecovery.aip"
    if work_dir.exists():
        shutil.rmtree(work_dir)
    if bundle_dir.exists():
        shutil.rmtree(bundle_dir)
    obj_dir.mkdir(parents=True, exist_ok=True)
    (bundle_dir / "Contents" / "MacOS").mkdir(parents=True, exist_ok=True)
    (bundle_dir / "Contents" / "Resources" / "pipl").mkdir(parents=True, exist_ok=True)

    include_flags = [
        f"-I{sdk_root / 'illustratorapi' / 'ate'}",
        f"-I{sdk_root / 'illustratorapi' / 'illustrator'}",
        f"-I{sdk_root / 'illustratorapi' / 'illustrator' / 'actions'}",
        f"-I{sdk_root / 'illustratorapi' / 'pica_sp'}",
        f"-I{sdk_root / 'samplecode' / 'common' / 'includes'}",
        f"-I{root / 'Sources'}",
        f"-I{root / 'HostMac'}",
    ]

    sdk_objcpp_sources = [
        sdk_root / "samplecode" / "common" / "source" / "AppContext.cpp",
        sdk_root / "samplecode" / "common" / "source" / "IllustratorSDK.cpp",
        sdk_root / "samplecode" / "common" / "source" / "Main.cpp",
        sdk_root / "samplecode" / "common" / "source" / "Plugin.cpp",
        sdk_root / "samplecode" / "common" / "source" / "Suites.cpp",
        sdk_root / "illustratorapi" / "illustrator" / "IAIUnicodeString.cpp",
        sdk_root / "illustratorapi" / "illustrator" / "IAIFilePath.cpp",
        root / "HostMac" / "CTTextRecoverySuites.cpp",
        root / "HostMac" / "CTTextRecoveryPlugin.cpp",
    ]
    arc_objcpp_sources = [
        root / "HostMac" / "CTMacVisionEngine.mm",
        root / "HostMac" / "AutosaveBridge.mm",
    ]
    pure_cpp_sources = [
        root / "Sources" / "TextMergeEngine.cpp",
        root / "Sources" / "GlyphMatchScorer.cpp",
        root / "Sources" / "VectorGlyphRasterizer.cpp",
        root / "Sources" / "FontShelfBridge.cpp",
        root / "Sources" / "HostPluginEntry.cpp",
    ]

    objects: list[str] = []
    common_flags = [
        "-target",
        "arm64-apple-macos12.0",
        "-isysroot",
        macos_sdk,
        "-std=c++17",
        "-stdlib=libc++",
        "-O2",
        "-fvisibility=hidden",
        "-fvisibility-inlines-hidden",
        "-fpascal-strings",
        "-DMAC_ENV",
        "-D__APPLE__",
        "-DOBJC_OLD_DISPATCH_PROTOTYPES=1",
        *include_flags,
    ]

    for src in sdk_objcpp_sources:
        obj = obj_dir / f"{src.stem}.o"
        cmd = [
            clang_bin,
            "-x",
            "objective-c++",
            *common_flags,
            "-Wno-deprecated-declarations",
            "-Wno-four-char-constants",
            "-Wno-unused-parameter",
            "-Wno-unused-variable",
            "-Wno-switch",
            "-Wno-conversion",
            "-Wno-null-conversion",
            "-c",
            str(src),
            "-o",
            str(obj),
        ]
        res = run(cmd)
        if res.returncode != 0:
            raise RuntimeError(f"编译 {src.name} 失败:\n{res.stderr}\n{res.stdout}")
        objects.append(str(obj))

    for src in arc_objcpp_sources:
        obj = obj_dir / f"{src.stem}.o"
        cmd = [
            clang_bin,
            "-x",
            "objective-c++",
            "-fobjc-arc",
            *common_flags,
            "-Wall",
            "-Wextra",
            "-Wno-deprecated-declarations",
            "-c",
            str(src),
            "-o",
            str(obj),
        ]
        res = run(cmd)
        if res.returncode != 0:
            raise RuntimeError(f"编译 {src.name} 失败:\n{res.stderr}\n{res.stdout}")
        objects.append(str(obj))

    for src in pure_cpp_sources:
        obj = obj_dir / f"{src.stem}.o"
        cmd = [
            clang_bin,
            "-x",
            "c++",
            *common_flags,
            "-Wall",
            "-Wextra",
            "-Werror",
            "-c",
            str(src),
            "-o",
            str(obj),
        ]
        res = run(cmd)
        if res.returncode != 0:
            raise RuntimeError(f"编译 {src.name} 失败:\n{res.stderr}\n{res.stdout}")
        objects.append(str(obj))

    binary_path = bundle_dir / "Contents" / "MacOS" / "CTTextRecovery"
    link_cmd = [
        clang_bin,
        "-target",
        "arm64-apple-macos12.0",
        "-isysroot",
        macos_sdk,
        "-bundle",
        "-stdlib=libc++",
        "-fobjc-link-runtime",
        "-ld_classic",
        "-framework",
        "Cocoa",
        "-framework",
        "CoreFoundation",
        "-framework",
        "CoreGraphics",
        "-framework",
        "CoreText",
        "-framework",
        "Vision",
        *objects,
        "-o",
        str(binary_path),
    ]
    link_res = run(link_cmd)
    if link_res.returncode != 0:
        raise RuntimeError(f"链接 CTTextRecovery.aip 失败:\n{link_res.stderr}\n{link_res.stdout}")

    # Generate official PiPL binary matching built-in 30.1.0 .aip layout (mi32 4-byte aligned entry + aligned pinm)
    import sys as _sys
    _prev_bytecode = _sys.dont_write_bytecode
    _sys.dont_write_bytecode = True
    try:
        pipl_gen_dir = str(sdk_root / "tools" / "pipl")
        if pipl_gen_dir not in _sys.path:
            _sys.path.insert(0, pipl_gen_dir)
        from pipl_gen.pipl_gen import pipl as _PiplBuilder  # type: ignore

        pipl_obj = _PiplBuilder()
        pipl_obj.add_plugin_entry("")
        pipl_obj.add_plugin_name("CTTextRecovery")
        pipl_path = bundle_dir / "Contents" / "Resources" / "pipl" / "plugin.pipl"
        pipl_obj.generate_pipl_bin(str(pipl_path))
    finally:
        _sys.dont_write_bytecode = _prev_bytecode
    if not pipl_path.is_file():
        raise RuntimeError("生成 plugin.pipl 失败")

    # Generate mandatory Data-Fork Carbon Resource Map (<CFBundleExecutable>.rsrc).
    # SweetPea's SPAccessSuite::AcquirePlugin calls CFBundleCopyResourceURL(..., "CTTextRecovery", "rsrc")
    # and CFBundleOpenBundleResourceMap() BEFORE looking up _PluginMain; missing .rsrc fails with '!Acq' (-50).
    empty_r = work_dir / "CTTextRecovery.r"
    empty_r.write_text("// Mandatory Carbon resource map for Adobe Illustrator SweetPea loader\n", encoding="utf-8")
    rsrc_path = bundle_dir / "Contents" / "Resources" / "CTTextRecovery.rsrc"
    rez_res = run(["xcrun", "Rez", "-useDF", "-o", str(rsrc_path), str(empty_r)])
    if rez_res.returncode != 0 or not rsrc_path.is_file():
        raise RuntimeError(f"生成 CTTextRecovery.rsrc 失败:\n{rez_res.stderr}\n{rez_res.stdout}")

    (bundle_dir / "Contents" / "PkgInfo").write_text("ARPIART5", encoding="ascii")
    info_plist = """<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
\t<key>CFBundleDevelopmentRegion</key>
\t<string>zh_CN</string>
\t<key>CFBundleDisplayName</key>
\t<string>CTTextRecovery</string>
\t<key>CFBundleExecutable</key>
\t<string>CTTextRecovery</string>
\t<key>CFBundleGetInfoString</key>
\t<string>CTTextRecovery 2.0.0 - Creative Toolbox v2</string>
\t<key>CFBundleIdentifier</key>
\t<string>io.creativetoolbox.illustrator.CTTextRecovery</string>
\t<key>CFBundleInfoDictionaryVersion</key>
\t<string>6.0</string>
\t<key>CFBundleName</key>
\t<string>CTTextRecovery</string>
\t<key>CFBundlePackageType</key>
\t<string>ARPI</string>
\t<key>CFBundleShortVersionString</key>
\t<string>2.0.0</string>
\t<key>CFBundleSignature</key>
\t<string>ART5</string>
\t<key>CFBundleSupportedPlatforms</key>
\t<array>
\t\t<string>MacOSX</string>
\t</array>
\t<key>CFBundleVersion</key>
\t<string>2.0.0</string>
\t<key>CSResourcesFileMapped</key>
\t<true/>
\t<key>LSMinimumSystemVersion</key>
\t<string>12.0</string>
\t<key>LSRequiresCarbon</key>
\t<true/>
</dict>
</plist>
"""
    (bundle_dir / "Contents" / "Info.plist").write_text(info_plist, encoding="utf-8")

    # Ad-hoc codesign bundle for Apple Silicon macOS
    sign_res = run(["codesign", "--force", "--sign", "-", str(bundle_dir)])
    if sign_res.returncode != 0:
        raise RuntimeError(f"Ad-hoc 签名失败:\n{sign_res.stderr}")

    file_out = run(["file", str(binary_path)]).stdout.strip()
    nm_out = run(["nm", "-gU", str(binary_path)]).stdout.strip()
    if "_PluginMain" not in nm_out:
        raise RuntimeError(f"产物缺少 _PluginMain 导出符号：\n{nm_out}")

    msg = (
        f"- 原生 `CTTextRecovery.aip` 构建：**成功**（产物：`{bundle_dir.relative_to(root)}`，"
        f"导出符号：`_PluginMain`，PiPL + Carbon `.rsrc`：已生成（{rsrc_path.stat().st_size} bytes），签名：Ad-hoc，`{file_out}`）"
    )
    notes.append(msg)
    print(msg)
    return notes


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--sanitize", action="store_true", help="Run ASan + UBSan test binary")
    parser.add_argument(
        "--probe-official-sample",
        action="store_true",
        help="Probe building official Illustrator SDK MenuPlay sample in isolated output directory",
    )
    parser.add_argument(
        "--build-aip",
        action="store_true",
        help="Build CTTextRecovery.aip Mach-O bundle against Illustrator 2026 SDK",
    )
    args = parser.parse_args()

    script_path = Path(__file__).resolve()
    root = script_path.parent.parent
    repo_root = root.parent.parent.parent

    notes: list[str] = []
    notes.extend(run_cpp_tests(root, sanitize=args.sanitize))
    if args.probe_official_sample:
        notes.extend(probe_official_sample(root, repo_root))
    if args.build_aip:
        notes.extend(build_ct_text_recovery_aip(root, repo_root))

    stamp = datetime.datetime.now().strftime("%Y-%m-%d %H:%M")
    validation_md = (
        f"# Illustrator 原生扩展（Phase 4 核心）验证记录\n\n"
        f"记录时间：{stamp}\n\n"
        + "\n".join(notes)
        + "\n\n说明：所有测试均在隔离构建目录内完成，未修改 `.runtime/illustrator-sdk-2026/`，未向本机 Illustrator 插件目录写入任何文件。\n"
    )
    (root / "VALIDATION.md").write_text(validation_md, encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
