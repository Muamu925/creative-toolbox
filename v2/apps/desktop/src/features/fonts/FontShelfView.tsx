import {
  Check,
  ChevronsUpDown,
  Columns,
  Download,
  FileText,
  FolderPlus,
  Plus,
  Power,
  Search,
  Sparkles,
  X,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { AppleSlider } from "../../components/AppleSlider";
import { readFontPreviewBytes } from "../../lib/fonts";
import { isTauriRuntime } from "../../lib/tauri";
import { copyClipboardText } from "../../lib/toolkit";
import {
  filterFonts,
  isCompareReady,
  MAX_COMPARE_FONTS,
  summarizeFontShelf,
  toggleCompareSelection,
  type FontAsset,
  type FontFilterState,
  type FontGroup,
  type FontLicenseTag,
} from "./model.ts";

export interface FontShelfViewProps {
  fonts: FontAsset[];
  groups: FontGroup[];
  localFolders?: string[];
  onToggleTempActivation?: (fontId: string, nextActivated: boolean) => void;
  onAddLocalFontFolder?: () => void;
  onRemoveLocalFontFolder?: (folderPath: string) => void;
  onCreateGroup?: (name: string) => void;
  onUpdateLicenseTag?: (font: FontAsset, licenseTag: FontLicenseTag) => void;
  onExportGlyphIndex?: () => void;
}

const LICENSE_LABELS: Record<FontLicenseTag, { label: string; tone: string }> = {
  free_commercial: { label: "免费商用", tone: "text-[var(--apple-green)]" },
  commercial_owned: { label: "已购商用", tone: "text-[var(--apple-blue-ink)]" },
  personal_only: { label: "仅限个人", tone: "text-[var(--apple-orange)]" },
  unknown: { label: "待核实", tone: "text-[var(--ink-muted)]" },
};

const MAX_VISIBLE_PREVIEW_FONTS = 8;

function base64ToUint8Array(b64: string): Uint8Array {
  const binary = window.atob(b64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) {
    bytes[i] = binary.charCodeAt(i);
  }
  return bytes;
}

function buildFontLicenseAuditMarkdown(fonts: FontAsset[]): string {
  const counts = {
    free_commercial: 0,
    commercial_owned: 0,
    personal_only: 0,
    unknown: 0,
  };
  for (const f of fonts) {
    counts[f.licenseTag] += 1;
  }
  const lines = [
    "# 字体商用授权核验清单",
    "",
    `- 生成时间：${new Date().toLocaleString()}`,
    `- 字体总数：${fonts.length}（免费商用 ${counts.free_commercial} · 已购商用 ${counts.commercial_owned} · 仅限个人 ${counts.personal_only} · 待核实 ${counts.unknown}）`,
    "",
    "| 字体家族 | 字重/样式 | 来源 | 授权标签 | 文件名 |",
    "| --- | --- | --- | --- | --- |",
  ];
  for (const f of fonts) {
    const sourceLabel = f.source === "local_folder" ? "本地未安装目录" : "系统字体库";
    const licenseLabel = LICENSE_LABELS[f.licenseTag].label;
    const fileName = (f.filePath?.split(/[\\/]/).at(-1) ?? "").replace(/\|/g, "\\|");
    lines.push(
      `| ${f.family.replace(/\|/g, "\\|")} | ${f.style} (${f.weight}) | ${sourceLabel} | ${licenseLabel} | ${fileName} |`
    );
  }
  return lines.join("\n");
}

export function FontShelfView({
  fonts,
  groups,
  localFolders = [],
  onToggleTempActivation,
  onAddLocalFontFolder,
  onRemoveLocalFontFolder,
  onCreateGroup,
  onUpdateLicenseTag,
  onExportGlyphIndex,
}: FontShelfViewProps) {
  const [newGroupName, setNewGroupName] = useState("");
  const [filter, setFilter] = useState<FontFilterState>({
    query: "",
    groupId: "all",
    licenseTag: "all",
    source: "all",
    onlyActivated: false,
  });
  const [sampleText, setSampleText] = useState(
    "设计工具箱 · Creative Typography 2026"
  );
  const [fontSize, setFontSize] = useState(26);
  const [lineHeight, setLineHeight] = useState(1.35);
  const [letterSpacing, setLetterSpacing] = useState(0);
  const [compareIds, setCompareIds] = useState<string[]>([]);
  const [compareMode, setCompareMode] = useState(false);
  const [previewFaces, setPreviewFaces] = useState<Record<string, string>>({});
  const [previewIds, setPreviewIds] = useState<string[]>([]);
  const previewRoot = useRef<HTMLDivElement>(null);
  const faceCache = useRef(new Map<string, FontFace>());
  const previewQueue = useRef(Promise.resolve());
  const failedFaces = useRef(new Set<string>());
  const [copiedAudit, setCopiedAudit] = useState(false);

  const stats = useMemo(() => summarizeFontShelf(fonts), [fonts]);
  const visible = useMemo(() => filterFonts(fonts, filter), [fonts, filter]);
  const compareFonts = useMemo(
    () => fonts.filter((f) => compareIds.includes(f.id)),
    [fonts, compareIds]
  );

  useEffect(() => {
    const nodes = [...(previewRoot.current?.querySelectorAll<HTMLElement>("[data-preview-font]") ?? [])];
    const onScreen = new Set<Element>();
    const observer = new IntersectionObserver((entries) => {
      for (const entry of entries) {
        if (entry.isIntersecting) onScreen.add(entry.target);
        else onScreen.delete(entry.target);
      }
      setPreviewIds(nodes.filter((node) => onScreen.has(node))
        .slice(0, MAX_VISIBLE_PREVIEW_FONTS)
        .map((node) => node.dataset.previewFont!));
    }, { rootMargin: "80px 0px" });
    setPreviewIds([]);
    nodes.forEach((node) => observer.observe(node));
    return () => observer.disconnect();
  }, [visible, compareMode, compareFonts]);

  useEffect(() => {
    if (!isTauriRuntime() || typeof FontFace === "undefined") return;
    let cancelled = false;
    const cache = faceCache.current;
    const wanted = new Set(previewIds);
    for (const [id, face] of cache) {
      if (!wanted.has(id)) {
        document.fonts.delete(face);
        cache.delete(id);
      }
    }
    const publish = () => setPreviewFaces(Object.fromEntries(
      [...cache].map(([id, face]) => [id, face.family])
    ));
    publish();

    async function loadFace(id: string) {
      if (cache.has(id) || failedFaces.current.has(id)) return;
      try {
        const payload = await readFontPreviewBytes(id);
        if (cancelled) return;
        const bytes = base64ToUint8Array(payload.data_base64);
        const family = `ct-preview-${id.replace(/[^a-zA-Z0-9_-]/g, "")}`;
        const face = new FontFace(family, bytes.buffer as ArrayBuffer);
        await face.load();
        if (!cancelled) {
          document.fonts.add(face);
          cache.set(id, face);
        }
      } catch {
        if (!cancelled) failedFaces.current.add(id);
      }
    }

    previewQueue.current = previewQueue.current.then(async () => {
      for (let i = 0; !cancelled && i < previewIds.length; i += 2) {
        await Promise.all(previewIds.slice(i, i + 2).map(loadFace));
        if (!cancelled) publish();
      }
    });
    return () => { cancelled = true; };
  }, [previewIds]);

  useEffect(() => {
    const cache = faceCache.current;
    return () => {
      for (const face of cache.values()) document.fonts.delete(face);
      cache.clear();
    };
  }, []);

  const handleExportLicenseAudit = async () => {
    const markdown = buildFontLicenseAuditMarkdown(visible);
    try {
      if (isTauriRuntime()) {
        await copyClipboardText(markdown);
      } else {
        await navigator.clipboard.writeText(markdown);
      }
      setCopiedAudit(true);
      window.setTimeout(() => setCopiedAudit(false), 2200);
    } catch {
      // ignore clipboard errors in restricted environments
    }
  };

  const resolvePreviewFontFamily = (font: FontAsset): string => {
    const face = previewFaces[font.id];
    return face ? `"${face}", "${font.family}", sans-serif` : `"${font.family}", sans-serif`;
  };

  const handleToggleCompare = (fontId: string) => {
    const { next } = toggleCompareSelection(compareIds, fontId);
    setCompareIds(next);
    if (!isCompareReady(next)) setCompareMode(false);
  };

  return (
    <div ref={previewRoot} className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="apple-search-pill flex h-[30px] w-[200px] items-center px-3">
          <Search
            className="mr-1.5 h-3.5 w-3.5 shrink-0 text-[var(--ink-muted)]"
            strokeWidth={1.9}
          />
          <input
            type="search"
            value={filter.query}
            onChange={(e) => setFilter({ ...filter, query: e.target.value })}
            placeholder="搜索字体"
            className="w-full bg-transparent text-[12.5px] text-[var(--ink-primary)] placeholder:text-[var(--ink-muted)] focus:outline-none"
          />
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={!isCompareReady(compareIds)}
            onClick={() => setCompareMode((v) => !v)}
            className={`apple-btn h-[30px] px-3 text-[12px] ${
              compareMode ? "apple-btn-primary" : "apple-btn-secondary"
            }`}
          >
            <Columns className="h-3.5 w-3.5" strokeWidth={1.8} />
            <span className="tabular-nums">
              {compareMode
                ? "退出对照"
                : `对照 (${compareIds.length}/${MAX_COMPARE_FONTS})`}
            </span>
          </button>
          <button
            type="button"
            disabled={visible.length === 0}
            onClick={() => void handleExportLicenseAudit()}
            className="apple-btn apple-btn-secondary h-[30px] px-3 text-[12px]"
          >
            {copiedAudit ? (
              <Check className="h-3.5 w-3.5 text-[var(--apple-green)]" strokeWidth={2.1} />
            ) : (
              <FileText className="h-3.5 w-3.5" strokeWidth={1.8} />
            )}
            <span>{copiedAudit ? "已复制授权清单" : "导出授权清单"}</span>
          </button>
          {onExportGlyphIndex && (
            <button
              type="button"
              onClick={onExportGlyphIndex}
              className="apple-btn apple-btn-secondary h-[30px] px-3 text-[12px]"
            >
              <Download className="h-3.5 w-3.5" strokeWidth={1.8} />
              <span>导出字形索引</span>
            </button>
          )}
          {onAddLocalFontFolder && (
            <button
              type="button"
              onClick={onAddLocalFontFolder}
              className="apple-btn apple-btn-primary h-[30px] px-3.5 text-[12px]"
            >
              <FolderPlus className="h-3.5 w-3.5" strokeWidth={1.8} />
              <span>添加目录</span>
            </button>
          )}
        </div>
      </div>

      {localFolders.length > 0 && (
        <div className="flex flex-wrap items-center gap-1.5">
          {localFolders.map((folder) => (
            <span
              key={folder}
              title={folder}
              className="inline-flex max-w-[320px] items-center gap-1.5 rounded-full bg-[var(--bg-group)] px-2.5 py-1 font-mono text-[11px] text-[var(--ink-secondary)] ring-1 ring-[var(--border-group)]"
            >
              <span className="truncate">{folder}</span>
              {onRemoveLocalFontFolder && (
                <button
                  type="button"
                  onClick={() => onRemoveLocalFontFolder(folder)}
                  aria-label="移除目录"
                  className="text-[var(--ink-muted)] hover:text-[var(--ink-primary)]"
                >
                  <X className="h-3 w-3" strokeWidth={2} />
                </button>
              )}
            </span>
          ))}
        </div>
      )}

      <section className="apple-group-padded grid grid-cols-1 gap-4 p-4 lg:grid-cols-12">
        <div className="lg:col-span-5">
          <label className="mb-1.5 block text-[11.5px] text-[var(--ink-muted)]">
            样张文本
          </label>
          <input
            type="text"
            value={sampleText}
            onChange={(e) => setSampleText(e.target.value)}
            className="apple-input h-8 w-full px-2.5 text-[13px]"
          />
        </div>
        <div className="lg:col-span-3">
          <label className="mb-1.5 flex justify-between text-[11.5px] text-[var(--ink-muted)]">
            <span>字号</span>
            <span className="tabular-nums font-mono text-[var(--ink-primary)]">
              {fontSize}px
            </span>
          </label>
          <AppleSlider min={14} max={64} value={fontSize} onChange={setFontSize} />
        </div>
        <div className="lg:col-span-2">
          <label className="mb-1.5 flex justify-between text-[11.5px] text-[var(--ink-muted)]">
            <span>行高</span>
            <span className="tabular-nums font-mono text-[var(--ink-primary)]">
              {lineHeight}
            </span>
          </label>
          <AppleSlider
            min={1}
            max={2.2}
            step={0.05}
            value={lineHeight}
            onChange={setLineHeight}
          />
        </div>
        <div className="lg:col-span-2">
          <label className="mb-1.5 flex justify-between text-[11.5px] text-[var(--ink-muted)]">
            <span>字距</span>
            <span className="tabular-nums font-mono text-[var(--ink-primary)]">
              {letterSpacing}px
            </span>
          </label>
          <AppleSlider
            min={-2}
            max={12}
            step={0.5}
            value={letterSpacing}
            onChange={setLetterSpacing}
          />
        </div>
      </section>

      {compareMode && compareFonts.length >= 2 ? (
        <section className="grid grid-cols-1 gap-4 md:grid-cols-2">
          {compareFonts.map((font) => (
            <div key={font.id} data-preview-font={font.source === "local_folder" ? font.id : undefined} className="apple-group-padded p-4">
              <div className="mb-3 flex items-center justify-between border-b border-[var(--divider)] pb-2">
                <span className="text-[13.5px] font-medium text-[var(--ink-primary)]">
                  {font.family} · {font.style}
                </span>
                <span
                  className={`text-[11.5px] font-medium ${LICENSE_LABELS[font.licenseTag].tone}`}
                >
                  {LICENSE_LABELS[font.licenseTag].label}
                </span>
              </div>
              <p
                style={{
                  fontFamily: resolvePreviewFontFamily(font),
                  fontSize: `${fontSize}px`,
                  lineHeight,
                  letterSpacing: `${letterSpacing}px`,
                  fontWeight: font.weight,
                }}
                className="break-words text-[var(--ink-primary)]"
              >
                {sampleText}
              </p>
            </div>
          ))}
        </section>
      ) : (
        <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
          <aside className="space-y-3 lg:col-span-3">
            <div className="apple-group">
              <button
                type="button"
                onClick={() => setFilter({ ...filter, groupId: "all" })}
                className={`apple-row w-full text-left text-[12.5px] ${
                  filter.groupId === "all"
                    ? "bg-[var(--apple-blue)] font-medium text-white"
                    : "apple-row-interactive text-[var(--ink-primary)]"
                }`}
              >
                <span>全部</span>
                <span className="tabular-nums font-mono text-[11px]">
                  {stats.total}
                </span>
              </button>
              {groups.map((g) => (
                <button
                  key={g.id}
                  type="button"
                  onClick={() => setFilter({ ...filter, groupId: g.id })}
                  className={`apple-row w-full text-left text-[12.5px] ${
                    filter.groupId === g.id
                      ? "bg-[var(--apple-blue)] font-medium text-white"
                      : "apple-row-interactive text-[var(--ink-primary)]"
                  }`}
                >
                  <span className="truncate">{g.name}</span>
                  <span className="tabular-nums font-mono text-[11px]">
                    {stats.byGroup[g.id] ?? 0}
                  </span>
                </button>
              ))}
            </div>

            {onCreateGroup && (
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  const trimmed = newGroupName.trim();
                  if (!trimmed) return;
                  onCreateGroup(trimmed);
                  setNewGroupName("");
                }}
                className="flex items-center gap-1.5"
              >
                <input
                  type="text"
                  value={newGroupName}
                  onChange={(e) => setNewGroupName(e.target.value)}
                  placeholder="新建分组"
                  className="apple-input h-8 min-w-0 flex-1 px-2.5 text-[12px]"
                />
                <button
                  type="submit"
                  aria-label="添加分组"
                  className="apple-btn apple-btn-secondary h-8 w-8 shrink-0 p-0"
                >
                  <Plus className="h-3.5 w-3.5" strokeWidth={2} />
                </button>
              </form>
            )}
          </aside>

          <section className="lg:col-span-9">
            <div className="apple-group">
              {visible.length === 0 ? (
                <div className="apple-row justify-center py-10 text-[13px] text-[var(--ink-muted)]">
                  无匹配字体
                </div>
              ) : (
                visible.map((font) => {
                  const selected = compareIds.includes(font.id);
                  const license = LICENSE_LABELS[font.licenseTag];
                  return (
                    <div
                      key={font.id}
                      data-preview-font={font.source === "local_folder" ? font.id : undefined}
                      className="apple-row flex-col items-stretch gap-2.5 py-3.5"
                    >
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="text-[13.5px] font-medium text-[var(--ink-primary)]">
                            {font.family}
                          </span>
                          <span className="text-[12px] text-[var(--ink-muted)]">
                            {font.style} · {font.weight}
                          </span>
                          <span className={`text-[11.5px] font-medium ${license.tone}`}>
                            {license.label}
                          </span>
                          {font.source === "local_folder" && previewFaces[font.id] && (
                            <span className="inline-flex items-center gap-1 rounded-full bg-[var(--apple-blue)]/10 px-2 py-0.5 text-[10.5px] font-medium text-[var(--apple-blue-ink)]">
                              <Sparkles className="h-2.5 w-2.5" strokeWidth={2} />
                              <span>真字形预览</span>
                            </span>
                          )}
                        </div>

                        <div className="flex items-center gap-1.5">
                          {onUpdateLicenseTag && (
                            <div className="relative inline-flex items-center">
                              <select
                                aria-label="授权状态"
                                value={font.licenseTag}
                                onChange={(e) =>
                                  onUpdateLicenseTag(
                                    font,
                                    e.target.value as FontLicenseTag
                                  )
                                }
                                className="apple-select h-7 pr-6 pl-2 text-[11.5px]"
                              >
                                <option value="free_commercial">免费商用</option>
                                <option value="commercial_owned">已购商用</option>
                                <option value="personal_only">仅限个人</option>
                                <option value="unknown">待核实</option>
                              </select>
                              <ChevronsUpDown
                                className="pointer-events-none absolute right-1.5 h-3 w-3 text-[var(--ink-muted)]"
                                strokeWidth={2}
                              />
                            </div>
                          )}
                          <button
                            type="button"
                            onClick={() => handleToggleCompare(font.id)}
                            className={`apple-btn h-7 px-2.5 text-[11.5px] ${
                              selected ? "apple-btn-primary" : "apple-btn-secondary"
                            }`}
                          >
                            {selected && <Check className="h-3 w-3" strokeWidth={2.2} />}
                            <span>{selected ? "已选" : "对照"}</span>
                          </button>

                          {font.source === "local_folder" &&
                            onToggleTempActivation && (
                              <button
                                type="button"
                                onClick={() =>
                                  onToggleTempActivation(font.id, !font.activated)
                                }
                                className={`apple-btn h-7 px-2.5 text-[11.5px] ${
                                  font.activated
                                    ? "apple-btn-secondary"
                                    : "apple-btn-primary"
                                }`}
                              >
                                <Power className="h-3 w-3" strokeWidth={1.8} />
                                <span>{font.activated ? "停用" : "激活"}</span>
                              </button>
                            )}
                        </div>
                      </div>

                      <p
                        style={{
                          fontFamily: resolvePreviewFontFamily(font),
                          fontSize: `${fontSize}px`,
                          lineHeight,
                          letterSpacing: `${letterSpacing}px`,
                          fontWeight: font.weight,
                        }}
                        className="overflow-hidden text-ellipsis whitespace-nowrap text-[var(--ink-primary)]"
                      >
                        {sampleText}
                      </p>
                    </div>
                  );
                })
              )}
            </div>
          </section>
        </div>
      )}
    </div>
  );
}
