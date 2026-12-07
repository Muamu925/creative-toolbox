# `ct-plugin.json` v1 共创插件协议规范

本协议吸收了 **Yunzai-Bot（目录即插件 + 锅巴式声明式配置 + 索引 PR 上架）** 与 **ZeroBot-Plugin（显式权限边界 + 物理禁用隔离 + 标准能力上下文）** 的社区共创经验。开发者无需修改主程序代码，也不必编写 Rust，即可接入新工具。

## 1. 目录即插件（Drop-in Discovery）

每个插件是一个独立目录，根目录必须包含 `ct-plugin.json`：

```text
<plugin-id>/
├── ct-plugin.json    # 必需：插件清单、权限、配置表单与执行声明
└── ...               # 可选：脚本文档、图标或前端静态资源
```

主程序启动及点击「重新扫描」时按以下顺序加载：
1. 内置目录：`v2/plugins/`（发行版随应用携带的默认示范插件）
2. 用户目录：`<DataDir>/plugins/`（支持环境变量 `CT_V2_DATA_DIR` 覆盖）

当内置与用户目录存在相同 `id` 时，用户目录优先覆盖；任意插件清单损坏不会影响主程序启动，而是集中记录在加载错误列表中供排查。

## 2. 清单字段定义

| 字段 | 类型 | 必填 | 说明 |
| --- | --- | --- | --- |
| `schema_version` | `number` | 是 | 固定为 `1` |
| `id` | `string` | 是 | 唯一标识，仅允许小写字母、数字、连字符，长度 2–48，首尾为字母数字（`^[a-z0-9][a-z0-9-]{0,46}[a-z0-9]$`） |
| `name` | `string` | 是 | 显示名称（正式简短） |
| `version` | `string` | 是 | SemVer 版本号，如 `1.0.0` |
| `description` | `string` | 是 | 一句话功能说明 |
| `author` | `string` | 是 | 作者或组织名 |
| `license` | `string` | 是 | SPDX 开源协议标识（如 `MIT`、`Apache-2.0`） |
| `homepage` | `string` | 否 | 项目仓库或说明链接 |
| `kind` | `string` | 是 | `cli-tool` \| `app-launcher` \| `host-script` \| `web-panel` |
| `category` | `string` | 是 | 分类名称，如 `图像与矢量`、`环境与启动`、`宿主增强` |
| `tags` | `string[]` | 否 | 检索关键词 |
| `default_enabled` | `boolean` | 否 | 首次发现时默认启用状态（默认 `true`） |
| `accepted_extensions` | `string[]` | 否 | 支持的文件后缀（不含点号、小写，如 `["png", "jpg", "webp"]`），用于工作台智能拖放匹配 |
| `permissions` | `string[]` | 否 | 显式声明所需权限，安装与启用前向用户展示 |
| `runtime` | `object` | 否 | 依赖的引擎声明（`id`、`kind`: `"builtin"` \| `"external"`、`label`） |
| `config_schema` | `array` | 否 | 锅巴式声明式配置字段数组，主壳自动渲染配置表单 |
| `action` | `object` | 条件必填 | `kind == "cli-tool"` 时必填，描述执行方式 |

### 2.1 权限枚举（`permissions`）

- `fs.read`：读取用户选定或拖入的文件
- `fs.write`：写出转换或处理后的输出文件
- `net.http`：访问网络（如查询出口 IP、拉取资源）
- `process.spawn`：拉起外部可执行程序或命令行引擎
- `host.illustrator`：与 Adobe Illustrator 宿主通信
- `host.photoshop`：与 Adobe Photoshop 宿主通信
- `clipboard`：读写系统剪贴板
- `system.fonts`：读取或临时激活系统字体
- `runtime.download`：按需下载外部开源引擎二进制

### 2.2 锅巴式配置字段（`config_schema`）

每个字段支持以下属性：
- `key`（必填，唯一，仅允许字母、数字、下划线、连字符）
- `label`（必填，中文显示名）
- `field_type`：`text` \| `number` \| `slider` \| `boolean` \| `select` \| `path`
- `description`（可选说明）
- `default`（默认值）
- `min` / `max` / `step`（用于 `number` / `slider`）
- `options`（`select` 类型必填，`[{ "value": "...", "label": "..." }]`）
- `required`（布尔值）

### 2.3 安全命令执行规范（`action`）

当 `kind == "cli-tool"` 时：

```json
"action": {
  "type": "cli",
  "binary": "builtin:vtracer",
  "input_mode": "multi_file",
  "output_suffix": ".svg",
  "args_template": [
    "--input", "{{input}}",
    "--output", "{{output}}",
    "--colormode", "{{config.color_mode}}"
  ]
}
```

- **禁止 Shell 拼接**：主程序将 `args_template` 逐项插值后直接作为参数数组传给操作系统 `exec` / `CreateProcess`，从根源杜绝空格、中文路径和特殊字符引发的命令注入。
- 支持占位符：`{{input}}`、`{{output}}`、`{{output_dir}}`、`{{input_stem}}`、`{{config.<key>}}`。

## 3. 社区共创上架流程（类似 `Yunzai-Bot-plugins-index`）

1. 在你自己的 GitHub 仓库根目录放置合法的 `ct-plugin.json` 并注明开源许可证。
2. 本地通过工具箱「插件集市 → 导入本地插件目录」完成自测。
3. 向索引清单 `registry/plugins-index.json`（或外置独立神器清单 `registry/external-tools.json`）提交 Pull Request，补充插件名称、简介、仓库地址、协议与声明权限。
4. 审核合并后，所有用户的工具箱集市均可浏览并安装；外部二进制一律直连官方 Release 并校验 SHA-256，不二次打包闭源或高传染协议二进制。

### v1 执行器约束（2026-12-06）

- 读取输入需要 `fs.read`，写入转换结果需要 `fs.write`，启动本机 CLI 需要 `process.spawn`。图像检查仅预览时只需读取权限。外部可执行程序继承当前用户的操作系统权限，安装此类插件意味着信任其程序及参数模板。
- `output_suffix` 是文件名后缀，如 `.svg`、`.inspect.json` 或 `-small.png`。目录分隔符、设备流标记、Windows 文件名禁用字符或结尾空格均会被拒绝。`output_dir` 默认为空，用户可指定绝对目录。转换结果遇到同名文件会保留旧件，并为新件加序号。
- 声明 `output_suffix` 的外部插件须在 `{{output}}` 生成一个普通文件。`{{output_dir}}` 指向该文件所在的临时目录。操作成功后，执行器发布该文件并在 `items[].output_path` 返回实际路径。其余临时文件随任务清理。
- 插值只解析模板一次。字符串参数独占参数起始位置时不可变成选项；负数仍可作为数值传入。需要传入以连字符起始的文本时，可按目标工具支持的语法使用固定参数名，如 `--label={{config.label}}`。
- 桌面命令 `run_plugin_action` 继续接受 `pluginId`、`inputFiles`、`configOverride`，并支持可选的 `taskId` 与 `timeoutSecs`。外部 CLI 每文件默认 120 秒，可设 1–3600 秒。桌面最多同时执行两个任务，每个多文件批次最多 256 项。通过 `plugin-task-progress` 接收逐文件进度、stdout 和 stderr，通过 `cancel_plugin_task` 传入同一任务 ID 取消。
- 取消时报告的 `cancelled` 为真，`total` 等于已处理项目数。已发布的文件和运行结果保留。内置转换在文件边界响应取消。外部 CLI 在超时或取消时结束直接子进程。
