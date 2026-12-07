#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

export const VALID_KINDS = new Set([
  "cli-tool",
  "app-launcher",
  "host-script",
  "web-panel",
]);

export const VALID_PERMISSIONS = new Set([
  "fs.read",
  "fs.write",
  "net.http",
  "process.spawn",
  "host.illustrator",
  "host.photoshop",
  "clipboard",
  "system.fonts",
  "runtime.download",
]);

export const VALID_FIELD_TYPES = new Set([
  "text",
  "number",
  "slider",
  "boolean",
  "select",
  "path",
]);

export const VALID_INPUT_MODES = new Set(["single_file", "multi_file", "none"]);

const PLUGIN_ID_RE = /^[a-z0-9][a-z0-9-]{0,46}[a-z0-9]$/;
const CONFIG_KEY_RE = /^[A-Za-z0-9_-]{1,64}$/;

export function isValidPluginId(id) {
  return typeof id === "string" && PLUGIN_ID_RE.test(id);
}

export function validateManifestObject(manifest) {
  const errors = [];
  if (!manifest || typeof manifest !== "object" || Array.isArray(manifest)) {
    return ["清单根节点必须是 JSON 对象"];
  }

  if (manifest.schema_version !== 1) {
    errors.push(`不支持的 schema_version: ${String(manifest.schema_version)}（仅支持 1）`);
  }

  if (!isValidPluginId(manifest.id)) {
    errors.push(`插件 id 非法: ${String(manifest.id)}`);
  }

  for (const field of ["name", "version", "description", "author", "license", "category"]) {
    if (typeof manifest[field] !== "string" || manifest[field].trim().length === 0) {
      errors.push(`必填字符串字段缺失或为空: ${field}`);
    }
  }

  if (!VALID_KINDS.has(manifest.kind)) {
    errors.push(`不支持的插件类型 kind: ${String(manifest.kind)}`);
  }

  if (manifest.permissions !== undefined) {
    if (!Array.isArray(manifest.permissions)) {
      errors.push("permissions 必须是字符串数组");
    } else {
      for (const perm of manifest.permissions) {
        if (!VALID_PERMISSIONS.has(perm)) {
          errors.push(`未知权限声明: ${String(perm)}`);
        }
      }
    }
  }

  if (manifest.config_schema !== undefined) {
    if (!Array.isArray(manifest.config_schema)) {
      errors.push("config_schema 必须是数组");
    } else {
      const seen = new Set();
      for (const field of manifest.config_schema) {
        if (!field || typeof field !== "object") {
          errors.push("config_schema 项必须是对象");
          continue;
        }
        if (typeof field.key !== "string" || !CONFIG_KEY_RE.test(field.key)) {
          errors.push(`config_schema.key 非法: ${String(field.key)}`);
        } else if (seen.has(field.key)) {
          errors.push(`config_schema.key 重复: ${field.key}`);
        } else {
          seen.add(field.key);
        }
        if (typeof field.label !== "string" || field.label.trim().length === 0) {
          errors.push(`配置字段 ${String(field.key)} 缺少 label`);
        }
        if (!VALID_FIELD_TYPES.has(field.field_type)) {
          errors.push(`配置字段 ${String(field.key)} 的 field_type 非法: ${String(field.field_type)}`);
        }
        if (field.field_type === "select") {
          if (!Array.isArray(field.options) || field.options.length === 0) {
            errors.push(`下拉字段 ${String(field.key)} 必须提供至少一个 options 选项`);
          }
        }
        if (
          typeof field.min === "number" &&
          typeof field.max === "number" &&
          field.min > field.max
        ) {
          errors.push(`数值字段 ${String(field.key)} 的 min(${field.min}) 大于 max(${field.max})`);
        }
      }
    }
  }

  if (manifest.kind === "cli-tool") {
    const action = manifest.action;
    if (!action || typeof action !== "object" || action.type !== "cli") {
      errors.push("cli-tool 插件必须声明 action.type === 'cli'");
    } else {
      if (typeof action.binary !== "string" || action.binary.trim().length === 0) {
        errors.push("cli action 缺少非空 binary");
      }
      if (!Array.isArray(action.args_template) || action.args_template.length === 0) {
        errors.push("cli action 缺少非空 args_template 数组");
      }
      if (action.input_mode !== undefined && !VALID_INPUT_MODES.has(action.input_mode)) {
        errors.push(`cli action input_mode 非法: ${String(action.input_mode)}`);
      }
      if (
        typeof action.output_suffix === "string" &&
        (action.output_suffix.includes("..") ||
          action.output_suffix.includes("/") ||
          action.output_suffix.includes("\\"))
      ) {
        errors.push(`output_suffix 不允许包含路径分隔符或 ..: ${action.output_suffix}`);
      }
    }
  }

  if (manifest.kind === "host-script" && manifest.action) {
    if (manifest.action.type !== "host_script") {
      errors.push("host-script 插件的 action.type 必须为 host_script");
    } else if (
      typeof manifest.action.script_entry !== "string" ||
      manifest.action.script_entry.includes("..") ||
      path.isAbsolute(manifest.action.script_entry)
    ) {
      errors.push("host_script.script_entry 必须是插件目录内的相对路径");
    }
  }

  return errors;
}

export function validatePluginDirectory(pluginDir) {
  const manifestPath = path.join(pluginDir, "ct-plugin.json");
  if (!fs.existsSync(manifestPath)) {
    return [`缺少 ct-plugin.json: ${pluginDir}`];
  }
  let parsed;
  try {
    parsed = JSON.parse(fs.readFileSync(manifestPath, "utf8"));
  } catch (err) {
    return [`JSON 解析失败 (${manifestPath}): ${err.message}`];
  }

  const errors = validateManifestObject(parsed);
  if (
    parsed.kind === "host-script" &&
    parsed.action?.type === "host_script" &&
    typeof parsed.action.script_entry === "string"
  ) {
    const scriptPath = path.join(pluginDir, parsed.action.script_entry);
    if (!fs.existsSync(scriptPath)) {
      errors.push(`声明的宿主脚本文件不存在: ${parsed.action.script_entry}`);
    }
  }
  return errors;
}

export function validateExternalToolsFile(filePath) {
  const errors = [];
  let data;
  try {
    data = JSON.parse(fs.readFileSync(filePath, "utf8"));
  } catch (err) {
    return [`无法解析 ${filePath}: ${err.message}`];
  }
  if (data.schema_version !== 1 || !Array.isArray(data.tools)) {
    return [`${filePath} 缺少有效的 schema_version=1 或 tools 数组`];
  }
  const seen = new Set();
  for (const tool of data.tools) {
    if (!isValidPluginId(tool.id)) {
      errors.push(`external-tools id 非法: ${String(tool.id)}`);
    } else if (seen.has(tool.id)) {
      errors.push(`external-tools id 重复: ${tool.id}`);
    } else {
      seen.add(tool.id);
    }
    for (const f of ["name", "category", "summary", "license", "homepage", "releases_url"]) {
      if (typeof tool[f] !== "string" || tool[f].trim().length === 0) {
        errors.push(`external-tools[${tool.id}] 缺少字段 ${f}`);
      }
    }
  }
  return errors;
}

export function validatePluginsIndexFile(filePath) {
  const errors = [];
  let data;
  try {
    data = JSON.parse(fs.readFileSync(filePath, "utf8"));
  } catch (err) {
    return [`无法解析 ${filePath}: ${err.message}`];
  }
  if (data.schema_version !== 1 || !Array.isArray(data.plugins)) {
    return [`${filePath} 缺少有效的 schema_version=1 或 plugins 数组`];
  }
  const seen = new Set();
  for (const entry of data.plugins) {
    if (!isValidPluginId(entry.id)) {
      errors.push(`plugins-index id 非法: ${String(entry.id)}`);
    } else if (seen.has(entry.id)) {
      errors.push(`plugins-index id 重复: ${entry.id}`);
    } else {
      seen.add(entry.id);
    }
    if (!VALID_KINDS.has(entry.kind)) {
      errors.push(`plugins-index[${entry.id}] kind 非法: ${String(entry.kind)}`);
    }
    if (!["installed", "available", "planned"].includes(entry.status)) {
      errors.push(`plugins-index[${entry.id}] status 非法: ${String(entry.status)}`);
    }
  }
  return errors;
}

function collectPluginSubdirs(rootDir) {
  if (!fs.existsSync(rootDir)) return [];
  return fs
    .readdirSync(rootDir, { withFileTypes: true })
    .filter((d) => d.isDirectory() && !d.name.startsWith("."))
    .map((d) => path.join(rootDir, d.name));
}

function runCli() {
  const args = process.argv.slice(2);
  const pluginFlagIdx = args.indexOf("--plugin");

  if (pluginFlagIdx !== -1) {
    const target = args[pluginFlagIdx + 1];
    if (!target) {
      console.error("请为 --plugin 提供插件目录路径");
      process.exit(1);
    }
    const errs = validatePluginDirectory(path.resolve(target));
    if (errs.length > 0) {
      console.error(`校验失败 (${target}):`);
      for (const e of errs) console.error(`  - ${e}`);
      process.exit(1);
    }
    console.log(`PASS: ${target}`);
    return;
  }

  const scriptDir = path.dirname(fileURLToPath(import.meta.url));
  const v2Root = path.resolve(scriptDir, "..");

  let totalChecked = 0;
  let totalErrors = 0;

  for (const group of ["plugins", "templates"]) {
    for (const dir of collectPluginSubdirs(path.join(v2Root, group))) {
      totalChecked += 1;
      const errs = validatePluginDirectory(dir);
      if (errs.length > 0) {
        totalErrors += errs.length;
        console.error(`FAIL [${group}/${path.basename(dir)}]:`);
        for (const e of errs) console.error(`  - ${e}`);
      } else {
        console.log(`PASS [${group}/${path.basename(dir)}]`);
      }
    }
  }

  const extPath = path.join(v2Root, "registry", "external-tools.json");
  if (fs.existsSync(extPath)) {
    totalChecked += 1;
    const errs = validateExternalToolsFile(extPath);
    if (errs.length > 0) {
      totalErrors += errs.length;
      console.error("FAIL [registry/external-tools.json]:");
      for (const e of errs) console.error(`  - ${e}`);
    } else {
      console.log("PASS [registry/external-tools.json]");
    }
  }

  const idxPath = path.join(v2Root, "registry", "plugins-index.json");
  if (fs.existsSync(idxPath)) {
    totalChecked += 1;
    const errs = validatePluginsIndexFile(idxPath);
    if (errs.length > 0) {
      totalErrors += errs.length;
      console.error("FAIL [registry/plugins-index.json]:");
      for (const e of errs) console.error(`  - ${e}`);
    } else {
      console.log("PASS [registry/plugins-index.json]");
    }
  }

  if (totalErrors > 0) {
    console.error(`\n共检查 ${totalChecked} 项，发现 ${totalErrors} 处错误。`);
    process.exit(1);
  }
  console.log(`\n全部通过：共校验 ${totalChecked} 项清单与索引文件，0 错误。`);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  runCli();
}
