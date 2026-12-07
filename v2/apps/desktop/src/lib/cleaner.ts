import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { isTauriRuntime } from "./tauri";

export type CleanerGroup = "creative" | "system" | "developer" | "trash";

export interface CleanupCategoryScan {
  id: string;
  group: CleanerGroup;
  title: string;
  description: string;
  default_selected: boolean;
  trash_safe: boolean;
  paths: string[];
  total_bytes: number;
  item_count: number;
  available: boolean;
}

export interface LargeFileEntry {
  path: string;
  file_name: string;
  size_bytes: number;
  modified_at?: number | null;
  kind: string;
}

export interface StorageCleanupScan {
  scanned_at: string;
  total_reclaimable_bytes: number;
  creative_bytes: number;
  system_bytes: number;
  developer_bytes: number;
  trash_bytes: number;
  categories: CleanupCategoryScan[];
  large_files: LargeFileEntry[];
}

export interface CleanupExecutionReport {
  dry_run: boolean;
  moved_to_trash_count: number;
  freed_bytes: number;
  skipped_paths: string[];
  completed_at: string;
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

export async function scanStorageCleanup(
  largeFileMinMb = 100
): Promise<StorageCleanupScan> {
  if (!isTauriRuntime()) {
    return {
      scanned_at: new Date().toISOString(),
      total_reclaimable_bytes: 0,
      creative_bytes: 0,
      system_bytes: 0,
      developer_bytes: 0,
      trash_bytes: 0,
      categories: [],
      large_files: [],
    };
  }
  return invoke<StorageCleanupScan>("scan_storage_cleanup", { largeFileMinMb });
}

export async function executeStorageCleanup(
  categoryIds: string[],
  largeFilePaths: string[],
  dryRun = false
): Promise<CleanupExecutionReport> {
  if (!isTauriRuntime()) {
    throw new Error("请在桌面客户端中执行储存清理");
  }
  return invoke<CleanupExecutionReport>("execute_storage_cleanup", {
    categoryIds,
    largeFilePaths,
    dryRun,
  });
}
