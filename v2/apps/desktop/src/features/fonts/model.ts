export type FontSource = "system" | "local_folder";

export type FontLicenseTag =
  | "free_commercial"
  | "commercial_owned"
  | "personal_only"
  | "unknown";

export interface FontAsset {
  id: string;
  family: string;
  style: string;
  weight: number;
  source: FontSource;
  filePath?: string;
  activated: boolean;
  groups: string[];
  licenseTag: FontLicenseTag;
  languageCoverage: ("zh" | "en" | "jp" | "num")[];
  notes?: string;
}

export interface FontGroup {
  id: string;
  name: string;
  description?: string;
}

export interface FontFilterState {
  query: string;
  groupId: string | "all";
  licenseTag: FontLicenseTag | "all";
  source: FontSource | "all";
  onlyActivated: boolean;
}

/**
 * 面向 Phase 4 Illustrator 转曲文字还原的跨模块字体候选匹配契约
 */
export interface GlyphCandidateMatch {
  fontId: string;
  family: string;
  style: string;
  score: number;
  iou: number;
  aspectSimilarity: number;
  requiresTempActivation: boolean;
}

export const MIN_COMPARE_FONTS = 2;
export const MAX_COMPARE_FONTS = 4;

export function filterFonts(
  fonts: FontAsset[],
  filter: FontFilterState
): FontAsset[] {
  const q = filter.query.trim().toLowerCase();
  return fonts.filter((font) => {
    if (filter.groupId !== "all" && !font.groups.includes(filter.groupId)) {
      return false;
    }
    if (filter.licenseTag !== "all" && font.licenseTag !== filter.licenseTag) {
      return false;
    }
    if (filter.source !== "all" && font.source !== filter.source) {
      return false;
    }
    if (filter.onlyActivated && !font.activated) {
      return false;
    }
    if (!q) return true;
    return (
      font.family.toLowerCase().includes(q) ||
      font.style.toLowerCase().includes(q) ||
      (font.notes ?? "").toLowerCase().includes(q) ||
      font.groups.some((g) => g.toLowerCase().includes(q))
    );
  });
}

export function toggleCompareSelection(
  selectedIds: string[],
  fontId: string
): { next: string[]; limitReached: boolean } {
  if (selectedIds.includes(fontId)) {
    return {
      next: selectedIds.filter((id) => id !== fontId),
      limitReached: false,
    };
  }
  if (selectedIds.length >= MAX_COMPARE_FONTS) {
    return {
      next: selectedIds,
      limitReached: true,
    };
  }
  return {
    next: [...selectedIds, fontId],
    limitReached: false,
  };
}

export function isCompareReady(selectedIds: string[]): boolean {
  return (
    selectedIds.length >= MIN_COMPARE_FONTS &&
    selectedIds.length <= MAX_COMPARE_FONTS
  );
}

export function summarizeFontShelf(fonts: FontAsset[]): {
  total: number;
  activated: number;
  localUnactivated: number;
  freeCommercial: number;
  byGroup: Record<string, number>;
} {
  const byGroup: Record<string, number> = {};
  let activated = 0;
  let localUnactivated = 0;
  let freeCommercial = 0;

  for (const font of fonts) {
    if (font.activated) activated += 1;
    if (font.source === "local_folder" && !font.activated) localUnactivated += 1;
    if (font.licenseTag === "free_commercial") freeCommercial += 1;
    for (const group of font.groups) {
      byGroup[group] = (byGroup[group] ?? 0) + 1;
    }
  }

  return {
    total: fonts.length,
    activated,
    localUnactivated,
    freeCommercial,
    byGroup,
  };
}
