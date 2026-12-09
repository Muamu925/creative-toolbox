import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import type {
  AppPathsInfo,
  ExternalToolView,
  MarketplaceIndex,
  PluginManifest,
  PluginRegistry,
  PluginRunReport,
  RuntimeView,
} from "../types/plugin";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

async function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await tauriInvoke<T>(command, args);
  } catch (err) {
    if (err instanceof Error) throw err;
    if (err && typeof err === "object" && "message" in err) {
      throw Object.assign(new Error(String(err.message)), { code: "code" in err ? err.code : undefined });
    }
    throw new Error(String(err));
  }
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && Boolean(window.__TAURI_INTERNALS__);
}

function assertTauri(): void {
  if (!isTauriRuntime()) {
    throw new Error("当前处于浏览器预览模式，请在 Tauri 桌面客户端中执行本地操作。");
  }
}

export async function listPlugins(): Promise<PluginRegistry> {
  if (!isTauriRuntime()) {
    return { plugins: [], load_errors: [] };
  }
  return invoke<PluginRegistry>("list_plugins");
}

export async function rescanPlugins(): Promise<PluginRegistry> {
  assertTauri();
  return invoke<PluginRegistry>("rescan_plugins");
}

export async function setPluginEnabled(pluginId: string, enabled: boolean): Promise<PluginRegistry> {
  assertTauri();
  return invoke<PluginRegistry>("set_plugin_enabled", { pluginId, enabled });
}

export async function savePluginConfig(
  pluginId: string,
  config: Record<string, unknown>
): Promise<PluginRegistry> {
  assertTauri();
  return invoke<PluginRegistry>("save_plugin_config", { pluginId, config });
}

export async function importLocalPlugin(sourceDir: string): Promise<[PluginManifest, PluginRegistry]> {
  assertTauri();
  return invoke<[PluginManifest, PluginRegistry]>("import_local_plugin", { sourceDir });
}

export async function installMarketplacePlugin(
  pluginId: string
): Promise<[PluginManifest, PluginRegistry]> {
  assertTauri();
  return invoke<[PluginManifest, PluginRegistry]>("install_marketplace_plugin", { pluginId });
}

export async function runPluginAction(
  pluginId: string,
  inputFiles: string[],
  configOverride?: Record<string, unknown>,
  taskId?: string
): Promise<PluginRunReport> {
  assertTauri();
  return invoke<PluginRunReport>("run_plugin_action", {
    pluginId,
    inputFiles,
    configOverride: configOverride ?? null,
    taskId,
  });
}

export function cancelPluginTask(taskId: string): Promise<void> {
  return invoke("cancel_plugin_task", { taskId });
}

export async function listExternalTools(refresh = false): Promise<ExternalToolView[]> {
  if (!isTauriRuntime()) {
    return [];
  }
  return invoke<ExternalToolView[]>("list_external_tools", { refresh });
}

export async function launchExternalTool(toolId: string): Promise<void> {
  assertTauri();
  await invoke("launch_external_tool", { toolId });
}

export async function setExternalToolPath(
  toolId: string,
  customPath: string | null
): Promise<ExternalToolView[]> {
  assertTauri();
  return invoke<ExternalToolView[]>("set_external_tool_path", { toolId, customPath });
}

export async function listRuntimes(): Promise<RuntimeView[]> {
  if (!isTauriRuntime()) {
    return [];
  }
  return invoke<RuntimeView[]>("list_runtimes");
}

export async function setRuntimePath(
  runtimeId: string,
  customPath: string | null
): Promise<RuntimeView[]> {
  assertTauri();
  return invoke<RuntimeView[]>("set_runtime_path", { runtimeId, customPath });
}

export async function getMarketplaceIndex(): Promise<MarketplaceIndex> {
  if (!isTauriRuntime()) {
    return { schema_version: 1, updated_at: "", plugins: [] };
  }
  return invoke<MarketplaceIndex>("get_marketplace_index");
}

export async function getAppPaths(): Promise<AppPathsInfo | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  return invoke<AppPathsInfo>("get_app_paths");
}

export async function saveLayoutGridExport(
  format: "jsx" | "svg",
  contents: string
): Promise<string | null> {
  assertTauri();
  return invoke<string | null>("save_layout_grid_export", { format, contents });
}

export async function openPathInOs(path: string): Promise<void> {
  assertTauri();
  await invoke("open_path_in_os", { path });
}

export async function openExternalUrl(url: string): Promise<void> {
  if (isTauriRuntime()) {
    await openUrl(url);
  } else {
    window.open(url, "_blank", "noopener,noreferrer");
  }
}

export async function pickFilesDialog(extensions?: string[]): Promise<string[]> {
  assertTauri();
  const result = await openDialog({
    multiple: true,
    directory: false,
    filters:
      extensions && extensions.length > 0
        ? [{ name: "支持的格式", extensions }]
        : undefined,
  });
  if (!result) return [];
  return Array.isArray(result) ? result : [result];
}

export async function pickSinglePathDialog(directory: boolean): Promise<string | null> {
  assertTauri();
  const result = await openDialog({
    multiple: false,
    directory,
  });
  if (!result) return null;
  return Array.isArray(result) ? result[0] ?? null : result;
}
