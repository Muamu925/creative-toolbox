import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { isTauriRuntime } from "./tauri";

export type WriteStatus = "seen" | "requested" | "updated" | "unconfirmed";

export interface AutosaveDocumentView {
  path: string;
  file_name: string;
  host_app: string;
  status: WriteStatus;
  evidence_level: number;
  file_modified_at?: number | null;
  requested_at?: number | null;
  written_path?: string | null;
  recorded_at: number;
  disk_exists: boolean;
  disk_size_bytes?: number | null;
  disk_modified_at?: number | null;
  reopen_verified: boolean;
  reopen_verified_at?: string | null;
}

export interface AutosaveSummary {
  total: number;
  updated: number;
  unconfirmed: number;
  requested: number;
  seen: number;
  reopen_verified: number;
}

export interface AutosaveGuardConfig {
  schema_version: number;
  enabled: boolean;
  interval_minutes: number;
  only_saved_documents: boolean;
  updated_by?: string | null;
  updated_at?: number | null;
}

export interface AutosavePluginHeartbeat {
  enabled: boolean;
  interval_minutes: number;
  only_saved_documents: boolean;
  last_tick_ts: number;
  last_save_ts: number;
  last_saved_file: string;
  last_status: string;
  save_count: number;
}

export interface AutosaveSnapshot {
  index_path: string;
  index_exists: boolean;
  warning?: string | null;
  checked_at: string;
  summary: AutosaveSummary;
  documents: AutosaveDocumentView[];
  guard_config?: AutosaveGuardConfig;
  plugin_heartbeat?: AutosavePluginHeartbeat | null;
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

export async function getAutosaveStatus(): Promise<AutosaveSnapshot> {
  if (!isTauriRuntime()) {
    return {
      index_path: "~/Library/Application Support/AutosaveLite/DocumentHistory/index.json",
      index_exists: false,
      warning: null,
      checked_at: new Date().toISOString(),
      summary: {
        total: 0,
        updated: 0,
        unconfirmed: 0,
        requested: 0,
        seen: 0,
        reopen_verified: 0,
      },
      documents: [],
      guard_config: {
        schema_version: 1,
        enabled: true,
        interval_minutes: 5,
        only_saved_documents: true,
      },
      plugin_heartbeat: null,
    };
  }
  return invoke<AutosaveSnapshot>("get_autosave_status");
}

export async function saveAutosaveGuardConfig(
  enabled: boolean,
  intervalMinutes: number,
  onlySavedDocuments = true
): Promise<AutosaveSnapshot> {
  if (!isTauriRuntime()) {
    const snap = await getAutosaveStatus();
    return {
      ...snap,
      guard_config: {
        schema_version: 1,
        enabled,
        interval_minutes: intervalMinutes,
        only_saved_documents: onlySavedDocuments,
      },
    };
  }
  return invoke<AutosaveSnapshot>("save_autosave_guard_config", {
    enabled,
    intervalMinutes,
    onlySavedDocuments,
  });
}

export async function markAutosaveReopenVerified(
  docPath: string,
  observedMtime: number | null,
  verified: boolean
): Promise<AutosaveSnapshot> {
  if (!isTauriRuntime()) {
    throw new Error("请在桌面客户端中更新核验记录");
  }
  return invoke<AutosaveSnapshot>("mark_autosave_reopen_verified", {
    docPath,
    observedMtime,
    verified,
  });
}
