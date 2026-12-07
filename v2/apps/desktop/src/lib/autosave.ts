import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { isTauriRuntime } from "./tauri";

export type IdleGuardMode = "observe" | "notify" | "autosave";

export type IdleActivityKind =
  | "observed"
  | "reminded"
  | "save_sent"
  | "skipped_busy"
  | "skipped_modal"
  | "skipped_untitled"
  | "skipped_aip"
  | "permission_required"
  | "error";

export interface IdleRule {
  id: string;
  app_name: string;
  match_patterns: string[];
  enabled: boolean;
  mode: IdleGuardMode;
  min_interval_secs: number;
  idle_threshold_secs: number;
  skip_untitled_windows: boolean;
  skip_when_aip_active: boolean;
}

export interface IdleAutosaveConfig {
  schema_version: number;
  master_enabled: boolean;
  global_mode: IdleGuardMode;
  rules: IdleRule[];
}

export interface IdleActivityEvent {
  timestamp: string;
  rule_id: string;
  app_name: string;
  window_title: string;
  idle_secs: number;
  kind: IdleActivityKind;
  message: string;
}

export interface IdleRuntimeSnapshot {
  config: IdleAutosaveConfig;
  platform: string;
  accessibility_trusted: boolean;
  worker_running: boolean;
  current_foreground_app?: string | null;
  current_window_title?: string | null;
  current_idle_secs: number;
  matched_rule_id?: string | null;
  next_eligible_in_secs?: number | null;
  aip_coordinator_active: boolean;
  total_saves_sent: number;
  total_reminders: number;
  events: IdleActivityEvent[];
}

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

export async function getIdleAutosaveState(): Promise<IdleRuntimeSnapshot | null> {
  if (!isTauriRuntime()) return null;
  return invoke<IdleRuntimeSnapshot>("get_idle_autosave_state");
}

export async function saveIdleAutosaveConfig(
  masterEnabled: boolean,
  globalMode: IdleGuardMode
): Promise<IdleRuntimeSnapshot> {
  if (!isTauriRuntime()) {
    throw new Error("闲时自动保存仅在桌面客户端中可用");
  }
  return invoke<IdleRuntimeSnapshot>("save_idle_autosave_config", {
    masterEnabled,
    globalMode,
  });
}

export async function upsertIdleAutosaveRule(
  rule: IdleRule
): Promise<IdleRuntimeSnapshot> {
  if (!isTauriRuntime()) {
    throw new Error("闲时自动保存仅在桌面客户端中可用");
  }
  return invoke<IdleRuntimeSnapshot>("upsert_idle_autosave_rule", { rule });
}

export async function deleteIdleAutosaveRule(
  ruleId: string
): Promise<IdleRuntimeSnapshot> {
  if (!isTauriRuntime()) {
    throw new Error("闲时自动保存仅在桌面客户端中可用");
  }
  return invoke<IdleRuntimeSnapshot>("delete_idle_autosave_rule", { ruleId });
}

export async function clearIdleAutosaveEvents(): Promise<IdleRuntimeSnapshot> {
  if (!isTauriRuntime()) {
    throw new Error("闲时自动保存仅在桌面客户端中可用");
  }
  return invoke<IdleRuntimeSnapshot>("clear_idle_autosave_events");
}

export async function listenIdleAutosaveEvents(
  handler: (event: IdleActivityEvent) => void
): Promise<() => void> {
  if (!isTauriRuntime()) return () => {};
  return listen<IdleActivityEvent>("autosave-idle-event", (e) => {
    handler(e.payload);
  });
}

export async function listenAutosaveSnapshotUpdates(
  handler: (docPath: string) => void
): Promise<() => void> {
  if (!isTauriRuntime()) return () => {};
  return listen<string>("autosave-snapshot-updated", (e) => {
    handler(e.payload);
  });
}
