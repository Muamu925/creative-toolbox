import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const script = fileURLToPath(new URL("./release-pack.mjs", import.meta.url));
const config = JSON.parse(readFileSync(new URL("../apps/desktop/src-tauri/tauri.conf.json", import.meta.url)));

test("merges Windows into the same-version manifest and fails closed on invalid inputs", (t) => {
  const directory = mkdtempSync(join(tmpdir(), "ct-release-pack-"));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  const priorPath = join(directory, "mac.json");
  const artifact = join(directory, "fixture-only.exe");
  const output = join(directory, "out");
  const manifestPath = join(output, "latest.json");
  const mac = { url: "https://example.invalid/mac.tar.gz", sha256: "a".repeat(64), package_kind: "app_tar_gz" };
  const prior = {
    schema_version: 1, version: config.version, channel: "stable", pub_date: "2026-12-07T06:05:40.294Z",
    notes: "Original notes", aip_plugin: { version: config.version, sha256: "b".repeat(64) },
    platforms: { "darwin-aarch64": mac },
  };
  writeFileSync(artifact, "merger unit-test fixture, never publish");
  writeFileSync(priorPath, JSON.stringify(prior));
  const run = (manifest) => spawnSync(process.execPath,
    [script, "--platform", "windows-x86_64", "--merge-manifest", manifest, "--artifact", artifact, "--out-dir", output],
    { encoding: "utf8" });
  const result = run(priorPath);
  assert.equal(result.status, 0, result.stderr);
  const original = readFileSync(manifestPath, "utf8");
  const merged = JSON.parse(original);
  assert.deepEqual(merged.platforms["darwin-aarch64"], mac);
  assert.deepEqual(merged.aip_plugin, prior.aip_plugin);
  assert.equal(merged.pub_date, prior.pub_date);
  assert.equal(merged.notes, prior.notes);
  assert.equal(merged.platforms["windows-x86_64"].package_kind, "nsis_exe");
  assert.match(merged.platforms["windows-x86_64"].sha256, /^[a-f0-9]{64}$/);

  for (const payload of ["{malformed:", JSON.stringify({ ...prior, version: "1.0.0" }),
    JSON.stringify({ ...prior, channel: "beta" })]) {
    writeFileSync(priorPath, payload);
    assert.notEqual(run(priorPath).status, 0);
    assert.equal(readFileSync(manifestPath, "utf8"), original);
  }
  assert.notEqual(run(join(directory, "missing.json")).status, 0);
  assert.equal(readFileSync(manifestPath, "utf8"), original);
});
