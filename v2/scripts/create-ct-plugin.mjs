#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  isValidPluginId,
  VALID_KINDS,
  validatePluginDirectory,
} from "./validate-plugins.mjs";

export function buildScaffoldManifest({
  id,
  name,
  kind = "cli-tool",
  category = "通用工具",
  author = "Community Author",
  license = "MIT",
}) {
  const base = {
    $schema: "../../sdk/ct-plugin.schema.json",
    schema_version: 1,
    id,
    name,
    version: "0.1.0",
    description: `${name} — 创作工具箱 v2 社区共创插件。`,
    author,
    license,
    kind,
    category,
    tags: [id],
    default_enabled: true,
    accepted_extensions: [],
    permissions: [],
    config_schema: [],
  };

  if (kind === "cli-tool") {
    return {
      ...base,
      accepted_extensions: ["png", "jpg"],
      permissions: ["fs.read", "fs.write", "process.spawn"],
      runtime: {
        id: "ffmpeg",
        kind: "external",
        label: "外部 CLI 引擎（请替换为实际引擎 ID）",
      },
      config_schema: [
        {
          key: "output_dir",
          label: "输出目录（留空则输出到原文件同目录）",
          field_type: "path",
          default: "",
        },
      ],
      action: {
        type: "cli",
        binary: "ffmpeg",
        input_mode: "multi_file",
        output_suffix: ".out",
        args_template: ["-i", "{{input}}", "{{output}}"],
      },
    };
  }

  if (kind === "app-launcher") {
    return {
      ...base,
      permissions: ["process.spawn", "net.http"],
      config_schema: [
        {
          key: "timezone",
          label: "目标进程时区（IANA）",
          field_type: "text",
          default: "America/Los_Angeles",
        },
      ],
      action: {
        type: "launcher",
        target_app: null,
        supports_timezone: true,
        supports_proxy: true,
        supports_hooks: true,
      },
    };
  }

  if (kind === "host-script") {
    return {
      ...base,
      permissions: ["host.illustrator", "fs.read"],
      config_schema: [
        {
          key: "prefix",
          label: "命名前缀",
          field_type: "text",
          default: "Artboard_",
        },
      ],
      action: {
        type: "host_script",
        host: "illustrator",
        script_entry: "scripts/main.jsx",
      },
    };
  }

  return {
    ...base,
    permissions: ["fs.read"],
    config_schema: [
      {
        key: "compact_mode",
        label: "紧凑视图",
        field_type: "boolean",
        default: false,
      },
    ],
  };
}

export function scaffoldPlugin(options) {
  const { id, name, kind = "cli-tool", outDir } = options;
  if (!isValidPluginId(id)) {
    throw new Error(`非法插件 ID: ${id}（仅支持 2-48 位小写字母、数字与连字符）`);
  }
  if (!VALID_KINDS.has(kind)) {
    throw new Error(`不支持的插件类型: ${kind}`);
  }
  if (!name || !name.trim()) {
    throw new Error("必须提供非空 --name");
  }

  const targetDir = path.resolve(outDir, id);
  if (fs.existsSync(targetDir)) {
    throw new Error(`目标目录已存在: ${targetDir}`);
  }

  fs.mkdirSync(targetDir, { recursive: true });
  const manifest = buildScaffoldManifest(options);
  fs.writeFileSync(
    path.join(targetDir, "ct-plugin.json"),
    `${JSON.stringify(manifest, null, 2)}\n`,
    "utf8"
  );

  const readme = `# ${name} (${id})\n\n- 类型：\`${kind}\`\n- 协议：\`ct-plugin.json\` v1\n\n## 本地导入测试\n\n1. 打开创作工具箱 v2 →「插件集市 → 导入本地插件目录」选择当前目录。\n2. 提交社区上架前运行校验：\n\n\`\`\`bash\nnode v2/scripts/validate-plugins.mjs --plugin "${targetDir}"\n\`\`\`\n`;
  fs.writeFileSync(path.join(targetDir, "README.md"), readme, "utf8");

  if (kind === "host-script") {
    const scriptsDir = path.join(targetDir, "scripts");
    fs.mkdirSync(scriptsDir, { recursive: true });
    fs.writeFileSync(
      path.join(scriptsDir, "main.jsx"),
      `// ${name} - Adobe ExtendScript starter\n(function () {\n  if (app.documents.length === 0) {\n    alert("请先打开一个文档。");\n    return;\n  }\n  alert("脚本已连接当前文档：" + app.activeDocument.name);\n})();\n`,
      "utf8"
    );
  } else if (kind === "web-panel") {
    fs.writeFileSync(
      path.join(targetDir, "index.html"),
      `<!doctype html>\n<html lang="zh-CN">\n<head><meta charset="utf-8"><title>${name}</title></head>\n<body><h1>${name}</h1><p>Creative Toolbox v2 Web Panel Plugin Starter</p></body>\n</html>\n`,
      "utf8"
    );
  }

  const errors = validatePluginDirectory(targetDir);
  if (errors.length > 0) {
    throw new Error(`生成的插件未通过校验: ${errors.join("; ")}`);
  }

  return targetDir;
}

function parseCliArgs(argv) {
  const opts = {};
  for (let i = 0; i < argv.length; i += 1) {
    const token = argv[i];
    if (token.startsWith("--")) {
      const key = token.slice(2);
      opts[key] = argv[i + 1];
      i += 1;
    }
  }
  return opts;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const raw = parseCliArgs(process.argv.slice(2));
  if (!raw.id || !raw.name) {
    console.error(
      "用法: node v2/scripts/create-ct-plugin.mjs --id <plugin-id> --name <名称> [--kind cli-tool|app-launcher|host-script|web-panel] [--category 分类] [--out 输出父目录]"
    );
    process.exit(1);
  }
  const created = scaffoldPlugin({
    id: raw.id,
    name: raw.name,
    kind: raw.kind || "cli-tool",
    category: raw.category || "通用工具",
    author: raw.author || "Community Author",
    license: raw.license || "MIT",
    outDir: raw.out || process.cwd(),
  });
  console.log(`已创建并通过校验：${created}`);
}
