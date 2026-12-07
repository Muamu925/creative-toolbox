# 在线更新架构与宝塔服务器托管指南

## 1. 更新源优先级与安全保障

创作工具箱 v2 内置原生 Rust `core-updater` 引擎（零第三方闭源依赖），默认采用 **GitHub 优先 → 宝塔个人服务器自动回退 → 自定义地址可选** 的策略：

1. **首选源（#1）**：`https://github.com/Muamu925/creative-toolbox/releases/latest/download/latest.json`
2. **备用源（#2）**：`https://toolbox.nichuan.shop/updates/latest.json`（宝塔 Linux `<YOUR_SERVER_IP>` 纯静态 Nginx 目录 `/www/creative-toolbox-updates/`，**0 常驻内存**）
3. **自定义源（#3，可选）**：在桌面端 **扩展与引擎 → 软件更新 → 源地址设置** 中可填写任意 HTTPS 清单地址或切换「仅 GitHub / 仅宝塔服务器 / 自定义地址」。
4. **双系统与架构自动识别**：客户端运行时自动计算当前平台标识（`darwin-aarch64` / `darwin-x86_64` / `windows-x86_64` / `windows-aarch64`），从同一份 `latest.json` 的 `platforms` 映射中精确匹配当前系统与包类型（`app_tar_gz` / `nsis_exe` / `msi` / `zip`）。

**安全机制**：
- 远端更新源强制要求 `https://`（仅本机 `127.0.0.1` / `localhost` 允许 `http://` 联调）。
- 后端 `UpdateSession` 严格绑定最近一次 `check_app_update` 的版本、候选地址、SHA-256 与包类型，拒绝前端伪造任意地址或篡改哈希。
- 无论从 GitHub 还是宝塔镜像下载，流式写入独立私密暂存目录并核对声明长度与 64 位 **SHA-256** 校验和，不匹配即刻清除。
- **macOS**：解包严格拒绝 `..` 路径穿越与越界符号链接，结构化校验 `CFBundleIdentifier == "io.creativetoolbox.v2"`、声明主程序与清单版本号；安装前同卷准备完整副本并原子切换，若 `open -n` 启动失败自动回滚旧包；重启后自动比对内置与已安装 `CTTextRecovery.aip` 的 SHA-256。
- **Windows**：严格校验安装包后缀（`.exe` / `.msi` / `.zip`）与 SHA-256 后，保留独立暂存目录并脱离主进程启动 NSIS 安装程序或 `msiexec /i`，同时退出当前桌面端以便无锁覆盖升级。
- 若当前有插件任务或 AI 流式对话运行中，自动阻止退出更新，避免打断创作。

---

## 2. 宝塔 Linux 服务器（`<YOUR_SERVER_IP>`）一次配置步骤

1. 在域名 DNS 中添加一条 A 记录：`toolbox.nichuan.shop` → `<YOUR_SERVER_IP>`。
2. 在宝塔面板新建纯静态站点 `toolbox.nichuan.shop`（根目录 `/www/creative-toolbox-updates`，不建数据库、不建 FTP、纯静态），并申请 Let's Encrypt SSL 证书开启强制 HTTPS。
3. 在该站点的 Nginx 配置中加入以下缓存与目录规则（不触碰任何其他站点）：

```nginx
location = /updates/latest.json {
    alias /www/creative-toolbox-updates/latest.json;
    add_header Cache-Control "no-cache, no-store, must-revalidate" always;
    default_type application/json;
}

location = /updates/latest-beta.json {
    alias /www/creative-toolbox-updates/latest-beta.json;
    add_header Cache-Control "no-cache, no-store, must-revalidate" always;
    default_type application/json;
}

location /updates/releases/ {
    alias /www/creative-toolbox-updates/releases/;
    add_header Cache-Control "public, max-age=2592000, immutable" always;
    autoindex off;
}
```

---

## 3. 每次发版的一键操作流程（单平台与双平台合并）

### 3.1 macOS 本地打包发版

```bash
# 1. 同步版本号（如升级到 2.1.0）并构建最新 Release .app
node v2/scripts/release-pack.mjs --set-version 2.1.0 --dry-run
pnpm --dir v2/apps/desktop tauri build --bundles app -- --offline

# 2. 生成 .app.tar.gz、计算双 SHA-256、生成 latest.json（可选 --upload-baota 同步宝塔）
node v2/scripts/release-pack.mjs \
  --platform darwin-aarch64 \
  --set-version 2.1.0 \
  --notes "新增双平台在线更新与 Windows 原生适配" \
  --upload-baota
```

### 3.2 合并 Windows 安装包到同一份 `latest.json`

在 Windows（或 GitHub Actions `windows-latest`）构建出 NSIS `.exe` 或 `.msi` 后，通过 `--merge-manifest` 合并保留已有 `darwin-aarch64` 条目并写入 `windows-x86_64` 条目：

```bash
node v2/scripts/release-pack.mjs \
  --platform windows-x86_64 \
  --set-version 2.1.0 \
  --artifact "path/to/CreativeToolboxV2_2.1.0_x64-setup.exe" \
  --merge-manifest "v2/target/release/bundle/updater/latest.json" \
  --notes "新增双平台在线更新与 Windows 原生适配"
```

### 3.3 双平台全自动 GitHub Actions 模板

已提供开箱即用的双系统 CI 模板：[CI_RELEASE_WORKFLOW.example.yml](./CI_RELEASE_WORKFLOW.example.yml)。复制到 `.github/workflows/release.yml` 后，推送 `v*.*.*` 标签即可自动构建 macOS + Windows 产物、合并生成统一 `latest.json` 并发布到 GitHub Releases。

```bash
# 手动发布到 GitHub Releases 示例（主源，宝塔作为自动回退源）
gh release create v2.1.0 \
  v2/target/release/bundle/updater/creative-toolbox-v2_2.1.0_darwin-aarch64.app.tar.gz \
  v2/target/release/bundle/updater/creative-toolbox-v2_2.1.0_windows-x86_64-setup.exe \
  v2/target/release/bundle/updater/latest.json \
  --title "创作工具箱 v2.1.0"
```
