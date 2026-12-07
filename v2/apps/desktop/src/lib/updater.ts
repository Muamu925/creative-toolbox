import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { isTauriRuntime } from "./tauri";

export type UpdateChannel = "stable" | "beta";
export type UpdatePackageKind = "app_tar_gz" | "nsis_exe" | "msi" | "zip";
export type UpdateSourceMode =
  | "github_then_server"
  | "github_only"
  | "server_only"
  | "custom";

export interface UpdaterConfig {
  schema_version: number;
  auto_check_on_startup: boolean;
  channel: UpdateChannel;
  source_mode: UpdateSourceMode;
  github_repo: string;
  server_base_url: string;
  custom_manifest_url: string;
  skipped_version?: string | null;
  last_checked_at?: string | null;
}

export interface UpdaterConfigUpdate {
  auto_check_on_startup: boolean;
  channel: UpdateChannel;
  source_mode: UpdateSourceMode;
  github_repo: string;
  server_base_url: string;
  custom_manifest_url: string;
  clear_skipped_version?: boolean;
}

export interface ResolvedSource {
  id: string;
  label: string;
  url: string;
  priority: number;
}

export interface AipHostSyncItem {
  app_name: string;
  plugins_dir: string;
  installed_aip_path: string;
  state: "up_to_date" | "update_available" | "not_installed";
  installed_sha256?: string | null;
}

export interface AipSyncReport {
  bundled_available: boolean;
  bundled_sha256?: string | null;
  needs_attention: boolean;
  hosts: AipHostSyncItem[];
}

export interface UpdaterStateView {
  current_version: string;
  platform_key: string;
  platform_label: string;
  config: UpdaterConfig;
  resolved_sources: ResolvedSource[];
  aip_sync: AipSyncReport;
}

export interface SourceProbeResult {
  id: string;
  label: string;
  url: string;
  priority: number;
  reachable: boolean;
  latency_ms: number;
  detail?: string | null;
}

export interface PlatformAsset {
  url: string;
  mirrors: string[];
  sha256: string;
  size_bytes?: number | null;
  package_kind?: UpdatePackageKind | null;
}

export interface UpdateCheckReport {
  status: "up_to_date" | "update_available" | "skipped" | "error";
  current_version: string;
  latest_version?: string | null;
  channel: string;
  pub_date?: string | null;
  notes: string;
  matched_source_id?: string | null;
  matched_source_label?: string | null;
  platform_key: string;
  asset?: PlatformAsset | null;
  probes: SourceProbeResult[];
  checked_at: string;
  error_message?: string | null;
}

export interface UpdateDownloadProgress {
  phase: "connecting" | "downloading" | "verifying" | "extracting" | "ready" | string;
  source_url: string;
  downloaded_bytes: number;
  total_bytes?: number | null;
  percent: number;
  speed_bps: number;
  message: string;
}

export interface StagedUpdatePackage {
  version: string;
  archive_path: string;
  staged_app_path: string;
  sha256: string;
  source_url: string;
  size_bytes: number;
}

export interface ApplyUpdateReceipt {
  should_exit_app: boolean;
  dev_mode_staged: boolean;
  target_app_path?: string | null;
  staged_app_path: string;
  message: string;
}

async function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await tauriInvoke<T>(command, args);
  } catch (err) {
    if (err instanceof Error) throw err;
    if (err && typeof err === "object" && "message" in err) {
      throw new Error(String(err.message));
    }
    throw new Error(String(err));
  }
}

export async function getUpdaterState(): Promise<UpdaterStateView> {
  if (!isTauriRuntime()) {
    return {
      current_version: "2.0.0",
      platform_key: "darwin-aarch64",
      platform_label: "macOS (Apple Silicon)",
      config: {
        schema_version: 1,
        auto_check_on_startup: true,
        channel: "stable",
        source_mode: "github_then_server",
        github_repo: "Muamu925/creative-toolbox",
        server_base_url: "https://toolbox.nichuan.shop/updates",
        custom_manifest_url: "",
        skipped_version: null,
        last_checked_at: null,
      },
      resolved_sources: [
        {
          id: "github",
          label: "GitHub Releases",
          url: "https://github.com/Muamu925/creative-toolbox/releases/latest/download/latest.json",
          priority: 1,
        },
        {
          id: "server",
          label: "宝塔个人服务器",
          url: "https://toolbox.nichuan.shop/updates/latest.json",
          priority: 2,
        },
      ],
      aip_sync: {
        bundled_available: false,
        bundled_sha256: null,
        needs_attention: false,
        hosts: [],
      },
    };
  }
  return invoke<UpdaterStateView>("get_updater_state");
}

export async function saveUpdaterConfig(
  update: UpdaterConfigUpdate
): Promise<UpdaterStateView> {
  if (!isTauriRuntime()) return getUpdaterState();
  return invoke<UpdaterStateView>("save_updater_config_cmd", { update });
}

export async function checkAppUpdate(
  force = true,
  probeAll = false
): Promise<UpdateCheckReport> {
  if (!isTauriRuntime()) {
    return {
      status: "up_to_date",
      current_version: "2.0.0",
      latest_version: "2.0.0",
      channel: "stable",
      pub_date: null,
      notes: "",
      matched_source_id: "github",
      matched_source_label: "GitHub Releases",
      platform_key: "darwin-aarch64",
      asset: null,
      probes: [],
      checked_at: new Date().toISOString(),
      error_message: null,
    };
  }
  return invoke<UpdateCheckReport>("check_app_update", { force, probeAll });
}

export async function skipUpdateVersion(
  version: string | null
): Promise<UpdaterStateView> {
  if (!isTauriRuntime()) return getUpdaterState();
  return invoke<UpdaterStateView>("skip_update_version", { version });
}

export async function downloadAppUpdate(
  version: string,
  urls: string[],
  expectedSha256: string,
  packageKind?: UpdatePackageKind | null
): Promise<StagedUpdatePackage> {
  return invoke<StagedUpdatePackage>("download_app_update", {
    version,
    urls,
    expectedSha256,
    packageKind: packageKind ?? null,
  });
}

export async function cancelAppUpdateDownload(): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke<void>("cancel_app_update_download");
}

export async function applyAppUpdateAndRestart(
  stagedAppPath: string
): Promise<ApplyUpdateReceipt> {
  return invoke<ApplyUpdateReceipt>("apply_app_update_and_restart", {
    stagedAppPath,
  });
}

export async function checkAipSyncStatus(): Promise<AipSyncReport> {
  if (!isTauriRuntime()) {
    return {
      bundled_available: false,
      bundled_sha256: null,
      needs_attention: false,
      hosts: [],
    };
  }
  return invoke<AipSyncReport>("check_aip_sync_status");
}

export async function listenUpdaterProgress(
  handler: (progress: UpdateDownloadProgress) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<UpdateDownloadProgress>("updater://progress", (event) => {
    handler(event.payload);
  });
}
