import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { isTauriRuntime } from "./tauri";

export interface ClipboardItem {
  id: string;
  content: string;
  preview: string;
  kind: "url" | "color" | "text" | string;
  pinned: boolean;
  created_at: string;
}

export interface TextSnippet {
  id: string;
  trigger: string;
  title: string;
  body: string;
  updated_at: string;
}

export interface ClipboardToolkitState {
  schema_version: number;
  history: ClipboardItem[];
  snippets: TextSnippet[];
}

export interface CleanedUrlResult {
  original: string;
  cleaned: string;
  removed_params: number;
}

export interface ShelfItemView {
  path: string;
  file_name: string;
  extension: string;
  size_bytes?: number | null;
  exists: boolean;
  is_dir: boolean;
  note?: string | null;
  pinned: boolean;
  added_at: string;
}

export interface ColorSwatch {
  id: string;
  label: string;
  r: number;
  g: number;
  b: number;
  hex: string;
  rgb_css: string;
  hsl_css: string;
  cmyk_css: string;
  created_at: string;
}

export interface VisionScanResult {
  text: string;
  lines: string[];
  barcodes: string[];
  source_image?: string | null;
  scanned_at: string;
}

export interface AppLeftoverEntry {
  path: string;
  category: string;
  size_bytes: number;
}

export interface InstalledAppAudit {
  app_name: string;
  app_path: string;
  bundle_id: string;
  app_size_bytes: number;
  leftover_bytes: number;
  leftovers: AppLeftoverEntry[];
}

export interface TrashLeftoversReport {
  moved_count: number;
  freed_bytes: number;
}

export interface ListeningPortEntry {
  pid: number;
  process_name: string;
  user: string;
  protocol: string;
  address: string;
  port: number;
  safe_to_stop: boolean;
}

export interface BrewOutdatedItem {
  name: string;
  kind: "formula" | "cask" | string;
  installed_version: string;
  current_version: string;
}

export interface BrewUpdateReport {
  brew_available: boolean;
  outdated: BrewOutdatedItem[];
  checked_at: string;
  note?: string | null;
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

// ── Keep Awake ──────────────────────────────────────────────────────────────

export async function getKeepAwakeStatus(): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>("get_keep_awake_status");
}

export async function toggleKeepAwake(): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>("toggle_keep_awake");
}

// ── Clipboard, Clean URL & Snippets ─────────────────────────────────────────

export async function getClipboardToolkit(): Promise<ClipboardToolkitState> {
  if (!isTauriRuntime()) {
    return { schema_version: 1, history: [], snippets: [] };
  }
  return invoke<ClipboardToolkitState>("get_clipboard_toolkit");
}

export async function captureSystemClipboard(): Promise<ClipboardToolkitState> {
  if (!isTauriRuntime()) {
    return { schema_version: 1, history: [], snippets: [] };
  }
  return invoke<ClipboardToolkitState>("capture_system_clipboard");
}

export async function copyClipboardText(
  text: string,
  recordHistory = false
): Promise<ClipboardToolkitState> {
  if (!isTauriRuntime()) {
    if (navigator.clipboard) {
      await navigator.clipboard.writeText(text).catch(() => {});
    }
    return { schema_version: 1, history: [], snippets: [] };
  }
  return invoke<ClipboardToolkitState>("copy_clipboard_text", {
    text,
    recordHistory,
  });
}

export async function toggleClipboardPin(id: string): Promise<ClipboardToolkitState> {
  if (!isTauriRuntime()) return { schema_version: 1, history: [], snippets: [] };
  return invoke<ClipboardToolkitState>("toggle_clipboard_pin", { id });
}

export async function deleteClipboardItem(id: string): Promise<ClipboardToolkitState> {
  if (!isTauriRuntime()) return { schema_version: 1, history: [], snippets: [] };
  return invoke<ClipboardToolkitState>("delete_clipboard_item", { id });
}

export async function cleanUrlTracking(
  url: string,
  copyToClipboard = true
): Promise<CleanedUrlResult> {
  if (!isTauriRuntime()) {
    return { original: url, cleaned: url, removed_params: 0 };
  }
  return invoke<CleanedUrlResult>("clean_url_tracking", {
    url,
    copyToClipboard,
  });
}

export async function saveTextSnippet(payload: {
  id?: string | null;
  trigger: string;
  title: string;
  body: string;
}): Promise<ClipboardToolkitState> {
  if (!isTauriRuntime()) return { schema_version: 1, history: [], snippets: [] };
  return invoke<ClipboardToolkitState>("save_text_snippet", {
    id: payload.id ?? null,
    trigger: payload.trigger,
    title: payload.title,
    body: payload.body,
  });
}

export async function deleteTextSnippet(id: string): Promise<ClipboardToolkitState> {
  if (!isTauriRuntime()) return { schema_version: 1, history: [], snippets: [] };
  return invoke<ClipboardToolkitState>("delete_text_snippet", { id });
}

// ── File Shelf ──────────────────────────────────────────────────────────────

export async function getFileShelf(): Promise<ShelfItemView[]> {
  if (!isTauriRuntime()) return [];
  return invoke<ShelfItemView[]>("get_file_shelf");
}

export async function addFileShelfItems(paths: string[]): Promise<ShelfItemView[]> {
  if (!isTauriRuntime()) return [];
  return invoke<ShelfItemView[]>("add_file_shelf_items", { paths });
}

export async function removeFileShelfItem(path: string): Promise<ShelfItemView[]> {
  if (!isTauriRuntime()) return [];
  return invoke<ShelfItemView[]>("remove_file_shelf_item", { path });
}

export async function toggleFileShelfPin(path: string): Promise<ShelfItemView[]> {
  if (!isTauriRuntime()) return [];
  return invoke<ShelfItemView[]>("toggle_file_shelf_pin", { path });
}

// ── Color Picker & Swatches ─────────────────────────────────────────────────

export async function getColorSwatches(): Promise<ColorSwatch[]> {
  if (!isTauriRuntime()) return [];
  return invoke<ColorSwatch[]>("get_color_swatches");
}

export async function pickScreenColor(): Promise<ColorSwatch[]> {
  if (!isTauriRuntime()) return [];
  return invoke<ColorSwatch[]>("pick_screen_color");
}

export async function addHexColorSwatch(
  hex: string,
  label?: string
): Promise<ColorSwatch[]> {
  if (!isTauriRuntime()) return [];
  return invoke<ColorSwatch[]>("add_hex_color_swatch", {
    hex,
    label: label ?? null,
  });
}

export async function deleteColorSwatch(id: string): Promise<ColorSwatch[]> {
  if (!isTauriRuntime()) return [];
  return invoke<ColorSwatch[]>("delete_color_swatch", { id });
}

// ── Offline Vision OCR & QR ─────────────────────────────────────────────────

export async function captureScreenOcr(): Promise<VisionScanResult | null> {
  if (!isTauriRuntime()) return null;
  return invoke<VisionScanResult | null>("capture_screen_ocr");
}

export async function recognizeImageOcr(imagePath: string): Promise<VisionScanResult> {
  if (!isTauriRuntime()) {
    return {
      text: "",
      lines: [],
      barcodes: [],
      source_image: imagePath,
      scanned_at: new Date().toISOString(),
    };
  }
  return invoke<VisionScanResult>("recognize_image_ocr", { imagePath });
}

// ── System Maintenance ──────────────────────────────────────────────────────

export async function scanAppLeftovers(): Promise<InstalledAppAudit[]> {
  if (!isTauriRuntime()) return [];
  return invoke<InstalledAppAudit[]>("scan_app_leftovers");
}

export async function trashAppLeftoverPaths(
  paths: string[]
): Promise<TrashLeftoversReport> {
  if (!isTauriRuntime()) return { moved_count: 0, freed_bytes: 0 };
  return invoke<TrashLeftoversReport>("trash_app_leftover_paths", { paths });
}

export async function listListeningPorts(): Promise<ListeningPortEntry[]> {
  if (!isTauriRuntime()) return [];
  return invoke<ListeningPortEntry[]>("list_listening_ports_cmd");
}

export async function stopPortProcess(pid: number): Promise<ListeningPortEntry[]> {
  if (!isTauriRuntime()) return [];
  return invoke<ListeningPortEntry[]>("stop_port_process_cmd", { pid });
}

export async function checkBrewUpdates(): Promise<BrewUpdateReport> {
  if (!isTauriRuntime()) {
    return {
      brew_available: false,
      outdated: [],
      checked_at: new Date().toISOString(),
      note: "当前不在桌面运行环境中",
    };
  }
  return invoke<BrewUpdateReport>("check_brew_updates_cmd");
}
