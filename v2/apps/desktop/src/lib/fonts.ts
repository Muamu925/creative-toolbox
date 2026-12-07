import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import type { FontAsset, FontGroup, FontLicenseTag, FontSource } from "../features/fonts/model";
import { isTauriRuntime } from "./tauri";

export interface BackendFontAsset {
  id: string;
  family: string;
  style: string;
  postscript_name: string;
  weight: number;
  glyph_count?: number | null;
  path: string;
  source: FontSource;
  activated: boolean;
  license_tag: FontLicenseTag;
  group_ids: string[];
  notes?: string | null;
}

export interface FontShelfSnapshot {
  local_folders: string[];
  groups: FontGroup[];
  fonts: BackendFontAsset[];
  active_temp_count: number;
  glyph_index_path: string;
  glyph_index_exists: boolean;
}

export interface GlyphIndexDocument {
  schema_version: number;
  generated_at: string;
  fonts: Array<{
    font_id: string;
    family: string;
    style: string;
    postscript_name: string;
    weight: number;
    path: string;
    source: FontSource;
    activated: boolean;
    license_tag: FontLicenseTag;
  }>;
}

export interface AipStartupStatus {
  plugin: string;
  version: string;
  startup_err: number;
  timestamp: number;
}

export interface AipScanCandidate {
  font_id: string;
  family: string;
  style: string;
  postscript_name: string;
  score: number;
  confidence: string;
  requires_temp_activation: boolean;
  ambiguous_top2: boolean;
}

export interface AipLastScanReport {
  timestamp: number;
  selected_paths: number;
  clustered_glyph_cells: number;
  evaluated_fonts: number;
  ocr_ok: boolean;
  recognized_text: string;
  ocr_confidence: number;
  estimated_font_size_pt: number;
  written_back: boolean;
  applied_font: string;
  backup_layer: string;
  candidates: AipScanCandidate[];
}

export interface AipBridgeStatus {
  glyph_index_path: string;
  glyph_index_exists: boolean;
  glyph_index_generated_at?: string | null;
  indexed_font_count: number;
  uninstalled_local_font_count: number;
  active_temp_font_count: number;
  plugin_bundle_detected: boolean;
  detected_plugin_paths: string[];
  sdk_present_in_workspace: boolean;
  engine_source_dir: string;
  plugin_startup?: AipStartupStatus | null;
  last_scan?: AipLastScanReport | null;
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

export function mapBackendFontAsset(raw: BackendFontAsset): FontAsset {
  return {
    id: raw.id,
    family: raw.family,
    style: raw.style,
    weight: raw.weight,
    source: raw.source,
    filePath: raw.path,
    activated: raw.activated,
    groups: raw.group_ids ?? [],
    licenseTag: raw.license_tag ?? "unknown",
    languageCoverage: ["zh", "en"],
    notes: raw.notes ?? undefined,
  };
}

export async function getFontShelf(includeSystemFonts = true): Promise<FontShelfSnapshot> {
  if (!isTauriRuntime()) {
    return {
      local_folders: [],
      groups: [
        { id: "commercial", name: "商用常用" },
        { id: "display", name: "标题展示" },
        { id: "body", name: "正文排版" },
      ],
      fonts: [],
      active_temp_count: 0,
      glyph_index_path: "",
      glyph_index_exists: false,
    };
  }
  return invoke<FontShelfSnapshot>("get_font_shelf", { includeSystemFonts });
}

export async function addFontFolder(folderPath: string): Promise<FontShelfSnapshot> {
  return invoke<FontShelfSnapshot>("add_font_folder", { folderPath });
}

export async function removeFontFolder(folderPath: string): Promise<FontShelfSnapshot> {
  return invoke<FontShelfSnapshot>("remove_font_folder", { folderPath });
}

export async function createFontGroup(name: string): Promise<FontShelfSnapshot> {
  return invoke<FontShelfSnapshot>("create_font_group", { name });
}

export async function updateFontMetadata(
  fontId: string,
  licenseTag: FontLicenseTag,
  groupIds: string[],
  notes: string | null
): Promise<FontShelfSnapshot> {
  return invoke<FontShelfSnapshot>("update_font_metadata", {
    fontId,
    licenseTag,
    groupIds,
    notes,
  });
}

export async function toggleFontTempActivation(
  fontId: string,
  active: boolean
): Promise<FontShelfSnapshot> {
  return invoke<FontShelfSnapshot>("toggle_font_temp_activation", {
    fontId,
    active,
  });
}

export interface FontPreviewBytes {
  font_id: string;
  mime: string;
  data_base64: string;
}

export async function readFontPreviewBytes(fontId: string): Promise<FontPreviewBytes> {
  return invoke<FontPreviewBytes>("read_font_preview_bytes", { fontId });
}

export async function exportFontGlyphIndex(
  includeSystemFonts = true
): Promise<GlyphIndexDocument> {
  return invoke<GlyphIndexDocument>("export_font_glyph_index", {
    includeSystemFonts,
  });
}

export interface IllustratorHostInfo {
  app_name: string;
  plugins_dir: string;
  installed: boolean;
  installed_plugin_path: string;
}

export async function getAipBridgeStatus(): Promise<AipBridgeStatus> {
  if (!isTauriRuntime()) {
    return {
      glyph_index_path: "",
      glyph_index_exists: false,
      glyph_index_generated_at: null,
      indexed_font_count: 0,
      uninstalled_local_font_count: 0,
      active_temp_font_count: 0,
      plugin_bundle_detected: false,
      detected_plugin_paths: [],
      sdk_present_in_workspace: false,
      engine_source_dir: "v2/native-extensions/illustrator-aip",
    };
  }
  return invoke<AipBridgeStatus>("get_aip_bridge_status");
}

export async function detectIllustratorHosts(): Promise<IllustratorHostInfo[]> {
  if (!isTauriRuntime()) return [];
  return invoke<IllustratorHostInfo[]>("detect_illustrator_hosts");
}

export async function installAipPlugin(pluginsDir: string): Promise<AipBridgeStatus> {
  if (!isTauriRuntime()) {
    throw new Error("请在桌面客户端中执行一键部署");
  }
  return invoke<AipBridgeStatus>("install_aip_plugin", { pluginsDir });
}
