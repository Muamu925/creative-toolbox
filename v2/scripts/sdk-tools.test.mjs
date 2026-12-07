import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  validateExternalToolsFile,
  validateManifestObject,
  validatePluginDirectory,
  validatePluginsIndexFile,
} from "./validate-plugins.mjs";
import { scaffoldPlugin } from "./create-ct-plugin.mjs";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const v2Root = path.resolve(__dirname, "..");

test("内置 plugins/、templates/ 与 registry/ 全部通过校验", () => {
  for (const dir of ["plugins/vtracer-svg", "plugins/image-inspector", "plugins/env-launcher-preview"]) {
    assert.deepEqual(validatePluginDirectory(path.join(v2Root, dir)), []);
  }
  for (const dir of [
    "templates/ffmpeg-to-gif",
    "templates/oxipng-optimize",
    "templates/illustrator-artboard-tidy",
  ]) {
    assert.deepEqual(validatePluginDirectory(path.join(v2Root, dir)), []);
  }
  assert.deepEqual(
    validateExternalToolsFile(path.join(v2Root, "registry", "external-tools.json")),
    []
  );
  assert.deepEqual(
    validatePluginsIndexFile(path.join(v2Root, "registry", "plugins-index.json")),
    []
  );
});

test("拦截非法插件 ID、重复 config key、越界 output_suffix 与缺失 cli action", () => {
  const errs = validateManifestObject({
    schema_version: 2,
    id: "../Evil_Plugin",
    name: "测试",
    version: "1.0.0",
    description: "desc",
    author: "a",
    license: "MIT",
    kind: "cli-tool",
    category: "测试",
    permissions: ["unknown.perm"],
    config_schema: [
      { key: "k1", label: "A", field_type: "select", options: [] },
      { key: "k1", label: "B", field_type: "number", min: 10, max: 5 },
    ],
    action: {
      type: "cli",
      binary: "ffmpeg",
      output_suffix: "../escape.png",
      args_template: [],
    },
  });

  assert.ok(errs.some((e) => e.includes("schema_version")));
  assert.ok(errs.some((e) => e.includes("id 非法")));
  assert.ok(errs.some((e) => e.includes("未知权限")));
  assert.ok(errs.some((e) => e.includes("key 重复")));
  assert.ok(errs.some((e) => e.includes("options")));
  assert.ok(errs.some((e) => e.includes("min(10) 大于 max(5)")));
  assert.ok(errs.some((e) => e.includes("args_template")));
  assert.ok(errs.some((e) => e.includes("output_suffix")));
});

test("create-ct-plugin 可为全部 4 种 kind 生成并通过校验", () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "ct-scaffold-"));
  try {
    for (const kind of ["cli-tool", "app-launcher", "host-script", "web-panel"]) {
      const id = `demo-${kind}`;
      const created = scaffoldPlugin({
        id,
        name: `示例 ${kind}`,
        kind,
        category: "测试分类",
        outDir: tmp,
      });
      assert.ok(fs.existsSync(path.join(created, "ct-plugin.json")));
      assert.ok(fs.existsSync(path.join(created, "README.md")));
      assert.deepEqual(validatePluginDirectory(created), []);
    }
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});
