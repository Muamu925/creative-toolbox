#!/usr/bin/env node
/**
 * Creative Toolbox v2 — Dual-Platform (macOS + Windows) Release Packager & Manifest Merger
 *
 * Automatically identifies target platform (`darwin-aarch64`, `darwin-x86_64`, `windows-x86_64`, `windows-aarch64`),
 * computes SHA-256 checksums, and merges multiple platform assets into a single `latest.json` / `latest-beta.json`.
 *
 * Usage:
 *   node v2/scripts/release-pack.mjs
 *   node v2/scripts/release-pack.mjs --set-version 2.1.0 --platform darwin-aarch64 --notes "更新说明"
 *   node v2/scripts/release-pack.mjs --platform windows-x86_64 --artifact path/to/setup.exe --merge-manifest v2/target/release/bundle/updater/latest.json
 *   node v2/scripts/release-pack.mjs --notes-file RELEASE_NOTES.md --upload-baota
 *   node v2/scripts/release-pack.mjs --dry-run
 */
import crypto from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const V2_ROOT = path.resolve(__dirname, "..");

function detectHostPlatformKey() {
  const p = process.platform;
  const a = process.arch;
  if (p === "darwin" && a === "arm64") return "darwin-aarch64";
  if (p === "darwin" && a === "x64") return "darwin-x86_64";
  if (p === "win32" && a === "x64") return "windows-x86_64";
  if (p === "win32" && a === "arm64") return "windows-aarch64";
  return `${p}-${a}`;
}

function parseArgs(argv) {
  const args = {
    setVersion: null,
    platform: detectHostPlatformKey(),
    artifact: null,
    mergeManifest: null,
    outDir: path.join(V2_ROOT, "target/release/bundle/updater"),
    channel: "stable",
    githubRepo: "Muamu925/creative-toolbox",
    serverBase: "https://toolbox.nichuan.shop/updates",
    notes: "",
    notesFile: null,
    uploadBaota: false,
    dryRun: false,
  };
  for (let i = 0; i < argv.length; i += 1) {
    const a = argv[i];
    if (a === "--set-version") args.setVersion = argv[++i];
    else if (a === "--platform") args.platform = argv[++i];
    else if (a === "--artifact") args.artifact = argv[++i];
    else if (a === "--merge-manifest") args.mergeManifest = argv[++i];
    else if (a === "--out-dir") args.outDir = argv[++i];
    else if (a === "--channel") args.channel = argv[++i] || "stable";
    else if (a === "--github-repo") args.githubRepo = argv[++i];
    else if (a === "--server-base") args.serverBase = argv[++i];
    else if (a === "--notes") args.notes = argv[++i] || "";
    else if (a === "--notes-file") args.notesFile = argv[++i];
    else if (a === "--upload-baota") args.uploadBaota = true;
    else if (a === "--dry-run") args.dryRun = true;
    else throw new Error(`未知参数：${a}`);
    if (["--set-version", "--artifact", "--platform", "--merge-manifest", "--out-dir"].includes(a) &&
        (!argv[i] || argv[i].startsWith("--"))) {
      throw new Error(`${a} 需要一个值`);
    }
  }
  return args;
}

function readMergeManifest(explicitPath, outputPath, version, channel) {
  const input = explicitPath ?? (fs.existsSync(outputPath) ? outputPath : null);
  if (!input) return null;
  const prior = JSON.parse(fs.readFileSync(input, "utf8"));
  if (!explicitPath && prior?.version !== version) return null;
  if (prior?.schema_version !== 1 || prior.version !== version || prior.channel !== channel ||
      !prior.platforms || typeof prior.platforms !== "object" || Array.isArray(prior.platforms) ||
      Object.keys(prior.platforms).length === 0) {
    throw new Error(`无法合并 ${input}：清单必须采用 schema 1，版本为 ${version}，且属于 ${channel} 通道。`);
  }
  return prior;
}

function sha256File(filePath) {
  const hash = crypto.createHash("sha256");
  hash.update(fs.readFileSync(filePath));
  return hash.digest("hex");
}

function inferPackageKind(fileName) {
  const lower = fileName.toLowerCase();
  if (lower.endsWith(".exe")) return "nsis_exe";
  if (lower.endsWith(".msi")) return "msi";
  if (lower.endsWith(".zip")) return "zip";
  return "app_tar_gz";
}

function syncVersionFiles(version) {
  if (!/^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(version)) {
    throw new Error(`无效版本号：${version}`);
  }
  const tauriConfPath = path.join(V2_ROOT, "apps/desktop/src-tauri/tauri.conf.json");
  const tauriConf = JSON.parse(fs.readFileSync(tauriConfPath, "utf8"));
  tauriConf.version = version;
  fs.writeFileSync(tauriConfPath, `${JSON.stringify(tauriConf, null, 2)}\n`);

  const pkgPath = path.join(V2_ROOT, "apps/desktop/package.json");
  const pkg = JSON.parse(fs.readFileSync(pkgPath, "utf8"));
  pkg.version = version;
  fs.writeFileSync(pkgPath, `${JSON.stringify(pkg, null, 2)}\n`);

  const cargoPath = path.join(V2_ROOT, "Cargo.toml");
  const cargoText = fs.readFileSync(cargoPath, "utf8");
  const replaced = cargoText.replace(
    /(\[workspace\.package\][\s\S]*?^version\s*=\s*")[^"]+(")/m,
    `$1${version}$2`
  );
  fs.writeFileSync(cargoPath, replaced);
  console.log(`[version] 已同步版本号至 ${version}（Cargo.toml / package.json / tauri.conf.json）`);
}

function locateDefaultWindowsInstaller() {
  const bundleRoot = path.join(V2_ROOT, "target/release/bundle");
  for (const dirName of ["nsis", "msi"]) {
    const dir = path.join(bundleRoot, dirName);
    if (!fs.existsSync(dir)) continue;
    const files = fs
      .readdirSync(dir)
      .filter((f) => f.endsWith(".exe") || f.endsWith(".msi"))
      .sort()
      .reverse();
    if (files.length > 0) {
      return path.join(dir, files[0]);
    }
  }
  return null;
}

function main() {
  const opts = parseArgs(process.argv.slice(2));
  const tauriConfPath = path.join(V2_ROOT, "apps/desktop/src-tauri/tauri.conf.json");
  const tauriConf = JSON.parse(fs.readFileSync(tauriConfPath, "utf8"));
  const version = opts.setVersion || tauriConf.version;
  if (!/^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(version)) {
    throw new Error(`无效版本号：${version}`);
  }
  if (!["darwin-aarch64", "darwin-x86_64", "windows-x86_64", "windows-aarch64"].includes(opts.platform)) {
    throw new Error(`不支持的发布平台：${opts.platform}`);
  }
  if (!["stable", "beta"].includes(opts.channel)) {
    throw new Error(`不支持的发布通道：${opts.channel}`);
  }
  const outDir = path.resolve(opts.outDir);
  const manifestFilename = opts.channel === "beta" ? "latest-beta.json" : "latest.json";
  const manifestPath = path.join(outDir, manifestFilename);
  const previous = readMergeManifest(opts.mergeManifest, manifestPath, version, opts.channel);
  if (opts.setVersion && !opts.dryRun && opts.setVersion !== tauriConf.version) {
    syncVersionFiles(opts.setVersion);
  }

  const isWindowsTarget = opts.platform.startsWith("windows-");
  let finalArtifactPath = null;
  let finalArtifactName = null;
  let bundledAipMeta = undefined;

  let notes = opts.notes.replace(/\\n/g, "\n");
  if (opts.notesFile && fs.existsSync(opts.notesFile)) {
    notes = fs.readFileSync(opts.notesFile, "utf8").trim();
  }
  if (!notes && typeof previous?.notes === "string") {
    notes = previous.notes;
  } else if (!notes) {
    notes = `### 创作工具箱 v${version}\n- 常规功能优化与双平台稳定性改进`;
  }

  if (isWindowsTarget) {
    const srcInstaller = opts.artifact || locateDefaultWindowsInstaller();
    if (!srcInstaller || !fs.existsSync(srcInstaller)) {
      if (opts.dryRun) {
        finalArtifactName = `creative-toolbox-v2_${version}_${opts.platform}-setup.exe`;
        finalArtifactPath = path.join(outDir, finalArtifactName);
      } else {
        throw new Error(
          "未找到 Windows 安装包（.exe/.msi），请先在 Windows 构建或通过 --artifact 指定安装包路径"
        );
      }
    } else {
      const ext = path.extname(srcInstaller).toLowerCase() || ".exe";
      finalArtifactName = `creative-toolbox-v2_${version}_${opts.platform}-setup${ext}`;
      finalArtifactPath = path.join(outDir, finalArtifactName);
      if (!opts.dryRun) {
        fs.mkdirSync(outDir, { recursive: true });
        if (path.resolve(srcInstaller) !== path.resolve(finalArtifactPath)) {
          fs.copyFileSync(srcInstaller, finalArtifactPath);
        }
      }
    }
  } else {
    const appName = `${tauriConf.productName}.app`;
    const macosDir = path.join(V2_ROOT, "target/release/bundle/macos");
    const appPath = path.join(macosDir, appName);
    finalArtifactName = `creative-toolbox-v2_${version}_${opts.platform}.app.tar.gz`;
    finalArtifactPath = path.join(outDir, finalArtifactName);

    if (!opts.dryRun) {
      if (!fs.existsSync(appPath)) {
        throw new Error(
          `未找到已构建的 ${appPath}，请先运行：pnpm --dir v2/apps/desktop tauri build --bundles app -- --offline`
        );
      }
      fs.mkdirSync(outDir, { recursive: true });
      execFileSync("tar", ["-czf", finalArtifactPath, "-C", macosDir, appName], {
        env: { ...process.env, COPYFILE_DISABLE: "1" },
        stdio: "inherit",
      });

      const bundledAipBin = path.join(
        appPath,
        "Contents/Resources/native-extensions/illustrator-aip/CTTextRecovery.aip/Contents/MacOS/CTTextRecovery"
      );
      if (fs.existsSync(bundledAipBin)) {
        bundledAipMeta = { version, sha256: sha256File(bundledAipBin) };
      }
    }
  }

  const serverBase = opts.serverBase.replace(/\/$/, "");
  const primaryUrl = `https://github.com/${opts.githubRepo}/releases/download/v${version}/${finalArtifactName}`;
  const mirrorUrl = `${serverBase}/releases/v${version}/${finalArtifactName}`;
  const packageKind = inferPackageKind(finalArtifactName);

  if (opts.dryRun) {
    console.log(
      JSON.stringify(
        {
          dry_run: true,
          version,
          platform: opts.platform,
          package_kind: packageKind,
          channel: opts.channel,
          artifact_path: finalArtifactPath,
          manifest_path: manifestPath,
          primary_url: primaryUrl,
          baota_mirror: mirrorUrl,
        },
        null,
        2
      )
    );
    return;
  }

  const artifactSha = sha256File(finalArtifactPath);
  const artifactSize = fs.statSync(finalArtifactPath).size;

  const manifest = {
    schema_version: 1,
    version,
    channel: opts.channel,
    pub_date: previous?.pub_date ?? new Date().toISOString(),
    notes,
    ...(bundledAipMeta || previous?.aip_plugin
      ? { aip_plugin: bundledAipMeta || previous.aip_plugin }
      : {}),
    platforms: {
      ...previous?.platforms,
      [opts.platform]: {
        url: primaryUrl,
        mirrors: [mirrorUrl],
        sha256: artifactSha,
        size_bytes: artifactSize,
        package_kind: packageKind,
      },
    },
  };

  const stagedManifest = `${manifestPath}.${process.pid}.tmp`;
  try {
    fs.writeFileSync(stagedManifest, `${JSON.stringify(manifest, null, 2)}\n`, { flag: "wx" });
    fs.renameSync(stagedManifest, manifestPath);
  } finally {
    if (fs.existsSync(stagedManifest)) fs.unlinkSync(stagedManifest);
  }
  console.log(`\n[OK] 已生成双平台兼容更新产物与清单：`);
  console.log(`  Platform: ${opts.platform} (${packageKind})`);
  console.log(`  Artifact: ${finalArtifactPath} (${(artifactSize / 1024 / 1024).toFixed(2)} MB)`);
  console.log(`  SHA-256 : ${artifactSha}`);
  console.log(`  Manifest: ${manifestPath} (包含平台: ${Object.keys(manifest.platforms).join(", ")})`);

  if (opts.uploadBaota) {
    const sshHelper = path.join(os.homedir(), ".codex/skills/yiyun-baota-ssh/scripts/yiyun_ssh.py");
    if (!fs.existsSync(sshHelper)) {
      throw new Error(`未找到宝塔 SSH 工具：${sshHelper}`);
    }
    const remoteBase = "/www/creative-toolbox-updates";
    const remoteRelDir = `${remoteBase}/releases/v${version}`;
    execFileSync("python3", [sshHelper, "exec", `mkdir -p '${remoteRelDir}'`], {
      stdio: "inherit",
    });
    execFileSync(
      "python3",
      [sshHelper, "upload", finalArtifactPath, `${remoteRelDir}/${finalArtifactName}`],
      { stdio: "inherit" }
    );
    execFileSync(
      "python3",
      [sshHelper, "upload", manifestPath, `${remoteBase}/${manifestFilename}.tmp`],
      { stdio: "inherit" }
    );
    execFileSync(
      "python3",
      [
        sshHelper,
        "exec",
        `mv -f '${remoteBase}/${manifestFilename}.tmp' '${remoteBase}/${manifestFilename}' && chmod -R a+rX '${remoteBase}'`,
      ],
      { stdio: "inherit" }
    );
    console.log(`[OK] 已原子同步至宝塔服务器：${remoteBase}/${manifestFilename}`);
  }

  console.log(`\n[GitHub Releases 发布命令参考]`);
  console.log(
    `gh release create v${version} "${finalArtifactPath}" "${manifestPath}" --title "创作工具箱 v${version}"`
  );
}

main();
