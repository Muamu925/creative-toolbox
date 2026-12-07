#!/usr/bin/env node
/**
 * Dual-Platform Release Mirror Sync & Integrity Verifier
 *
 * Downloads (or reads from a local staging folder) a GitHub Release's `latest.json`
 * and every declared platform artifact, validates all SHA-256 checksums locally,
 * uploads atomically to an authorized SSH/SCP mirror target, and re-verifies the
 * public HTTPS endpoint byte-for-byte.
 *
 * Never stores credentials or private host IPs in repository source.
 *
 * Example:
 *   node scripts/sync-baota-release.mjs \
 *     --repo Muamu925/creative-toolbox \
 *     --tag v2.0.1 \
 *     --ssh-target my-baota-alias \
 *     --remote-dir /www/creative-toolbox-updates \
 *     --public-base https://toolbox.nichuan.shop/updates
 */

import { spawnSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

function parseArgs(argv) {
  const opts = {
    repo: "Muamu925/creative-toolbox",
    tag: "",
    channel: "stable",
    fromDir: "",
    sshTarget: "",
    remoteDir: "/www/creative-toolbox-updates",
    publicBase: "https://toolbox.nichuan.shop/updates",
    dryRun: false,
  };
  for (let i = 0; i < argv.length; i++) {
    const k = argv[i];
    if (k === "--repo" && argv[i + 1]) opts.repo = argv[++i];
    else if (k === "--tag" && argv[i + 1]) opts.tag = argv[++i];
    else if (k === "--channel" && argv[i + 1]) opts.channel = argv[++i];
    else if (k === "--from-dir" && argv[i + 1]) opts.fromDir = argv[++i];
    else if (k === "--ssh-target" && argv[i + 1]) opts.sshTarget = argv[++i];
    else if (k === "--remote-dir" && argv[i + 1]) opts.remoteDir = argv[++i];
    else if (k === "--public-base" && argv[i + 1]) opts.publicBase = argv[++i];
    else if (k === "--dry-run") opts.dryRun = true;
  }
  return opts;
}

function sha256File(filePath) {
  const hash = crypto.createHash("sha256");
  hash.update(fs.readFileSync(filePath));
  return hash.digest("hex");
}

function runChecked(cmd, args, label) {
  const res = spawnSync(cmd, args, { stdio: "inherit" });
  if (res.status !== 0) {
    throw new Error(`${label} failed (exit ${res.status ?? "signal"})`);
  }
}

async function downloadFile(url, dest) {
  const resp = await fetch(url, { redirect: "follow" });
  if (!resp.ok) {
    throw new Error(`HTTP ${resp.status} downloading ${url}`);
  }
  const buf = Buffer.from(await resp.arrayBuffer());
  fs.writeFileSync(dest, buf);
  return buf.length;
}

async function verifyPublicUrl(url, expectedSha, expectedSize) {
  const resp = await fetch(url, { redirect: "follow" });
  if (!resp.ok) {
    throw new Error(`Mirror verify failed: HTTP ${resp.status} for ${url}`);
  }
  const buf = Buffer.from(await resp.arrayBuffer());
  const actualSha = crypto.createHash("sha256").update(buf).digest("hex");
  if (expectedSize != null && buf.length !== expectedSize) {
    throw new Error(`Mirror size mismatch for ${url}: got ${buf.length}, expected ${expectedSize}`);
  }
  if (actualSha !== expectedSha) {
    throw new Error(`Mirror SHA-256 mismatch for ${url}: got ${actualSha}, expected ${expectedSha}`);
  }
  return { size: buf.length, sha256: actualSha };
}

async function main() {
  const opts = parseArgs(process.argv.slice(2));
  if (!opts.tag && !opts.fromDir) {
    console.error("Usage: node scripts/sync-baota-release.mjs --tag v2.0.1 --ssh-target <alias> [--dry-run]");
    process.exit(1);
  }
  const manifestName = opts.channel === "beta" ? "latest-beta.json" : "latest.json";
  const workDir = fs.mkdtempSync(path.join(os.tmpdir(), "ct-mirror-sync-"));

  try {
    const manifestLocal = path.join(workDir, manifestName);
    if (opts.fromDir) {
      fs.copyFileSync(path.join(opts.fromDir, manifestName), manifestLocal);
    } else {
      const ghUrl = `https://github.com/${opts.repo}/releases/download/${opts.tag}/${manifestName}`;
      console.log(`[1/4] Fetching ${ghUrl}`);
      await downloadFile(ghUrl, manifestLocal);
    }

    const manifest = JSON.parse(fs.readFileSync(manifestLocal, "utf8"));
    const platforms = Object.entries(manifest.platforms || {});
    if (platforms.length === 0) {
      throw new Error(`Manifest ${manifestName} contains no platform entries`);
    }

    const stagedFiles = [{ name: manifestName, localPath: manifestLocal, sha256: sha256File(manifestLocal), size: fs.statSync(manifestLocal).size }];

    console.log(`[2/4] Verifying ${platforms.length} platform artifacts for v${manifest.version}...`);
    for (const [key, asset] of platforms) {
      const fileName = path.basename(new URL(asset.url).pathname);
      const dest = path.join(workDir, fileName);
      if (opts.fromDir) {
        fs.copyFileSync(path.join(opts.fromDir, fileName), dest);
      } else {
        await downloadFile(asset.url, dest);
      }
      const actualSha = sha256File(dest);
      const actualSize = fs.statSync(dest).size;
      if (actualSha !== asset.sha256) {
        throw new Error(`SHA-256 mismatch for ${key} (${fileName}): got ${actualSha}, expected ${asset.sha256}`);
      }
      if (asset.size_bytes && actualSize !== asset.size_bytes) {
        throw new Error(`Size mismatch for ${key} (${fileName}): got ${actualSize}, expected ${asset.size_bytes}`);
      }
      console.log(`  OK [${key}] ${fileName} (${actualSize} B, sha256=${actualSha.slice(0, 12)}...)`);
      stagedFiles.push({ name: fileName, localPath: dest, sha256: actualSha, size: actualSize });
    }

    if (opts.dryRun) {
      console.log("[dry-run] Local verification complete; skipping upload.");
      return;
    }
    if (!opts.sshTarget) {
      throw new Error("Missing --ssh-target <ssh-host-alias> (pass --dry-run to verify without uploading)");
    }

    console.log(`[3/4] Uploading atomically to ${opts.sshTarget}:${opts.remoteDir}...`);
    // Upload artifacts first, then swap manifest last so clients never see a dangling manifest.
    const uploadOrder = [
      ...stagedFiles.filter((f) => f.name !== manifestName),
      ...stagedFiles.filter((f) => f.name === manifestName),
    ];
    for (const item of uploadOrder) {
      const tmpRemote = `${opts.remoteDir}/.${item.name}.uploading`;
      const finalRemote = `${opts.remoteDir}/${item.name}`;
      runChecked("scp", [item.localPath, `${opts.sshTarget}:${tmpRemote}`], `scp ${item.name}`);
      runChecked(
        "ssh",
        [opts.sshTarget, `mv -f "${tmpRemote}" "${finalRemote}" && chmod 644 "${finalRemote}"`],
        `atomic swap ${item.name}`
      );
    }

    const base = opts.publicBase.replace(/\/+$/, "");
    console.log(`[4/4] Re-verifying live mirror at ${base}...`);
    for (const item of stagedFiles) {
      const url = `${base}/${item.name}`;
      await verifyPublicUrl(url, item.sha256, item.size);
      console.log(`  LIVE OK ${url}`);
    }
    console.log(`\nMirror sync succeeded for v${manifest.version} (${platforms.length} platforms).`);
  } finally {
    fs.rmSync(workDir, { recursive: true, force: true });
  }
}

main().catch((err) => {
  console.error(`[sync-baota-release] ERROR: ${err.message}`);
  process.exit(1);
});
