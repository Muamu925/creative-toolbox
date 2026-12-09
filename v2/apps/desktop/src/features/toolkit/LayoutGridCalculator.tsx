import {
  BookOpen,
  Check,
  Code2,
  Copy,
  Download,
  FileCode2,
  FolderOpen,
  Grid2x2,
  Layers,
  ListChecks,
  Sparkles,
} from "lucide-react";
import { useMemo, useState } from "react";
import { AppleSwitch } from "../../components/AppleSwitch";
import {
  buildSpecFromPreset,
  computeMarginCanon,
  exportCssGridSnippet,
  exportGridSvg,
  exportGuidesCoordinateSheet,
  exportIllustratorJsx,
  GRID_CANVAS_PRESETS,
  round2,
  solveLayoutGrid,
  type GridUnit,
  type LayoutGridSpec,
  type MarginCanonId,
} from "../../lib/layoutGrid";
import { isTauriRuntime, openPathInOs, saveLayoutGridExport } from "../../lib/tauri";
import { copyClipboardText } from "../../lib/toolkit";

interface LayoutGridCalculatorProps {
  onNotify: (msg: string) => void;
}

type TableTab = "spans" | "gerstner" | "guides";

const MARGIN_CANON_BUTTONS: Array<{ id: MarginCanonId; label: string; hint: string }> = [
  { id: "van_de_graaf_9", label: "范德格拉夫 9 等分", hint: "2:3:4:6 典籍比例" },
  { id: "twelfths_12", label: "12 等分法", hint: "56% 高利用率版心" },
  { id: "swiss_asymmetric", label: "瑞士非对称", hint: "慷慨地脚留白" },
  { id: "cjk_adhesive", label: "中文胶装", hint: "订口 > 切口" },
  { id: "uniform", label: "等距四边", hint: "均衡现代留白" },
];

function downloadTextFile(filename: string, content: string, mime: string) {
  const blob = new Blob([content], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export function LayoutGridCalculator({ onNotify }: LayoutGridCalculatorProps) {
  const [presetId, setPresetId] = useState<string>(GRID_CANVAS_PRESETS[0].id);
  const [marginCanon, setMarginCanon] = useState<MarginCanonId>(
    GRID_CANVAS_PRESETS[0].marginCanon
  );
  const [spec, setSpec] = useState<LayoutGridSpec>(() =>
    buildSpecFromPreset(GRID_CANVAS_PRESETS[0])
  );
  const [showBaselineLines, setShowBaselineLines] = useState(true);
  const [tableTab, setTableTab] = useState<TableTab>("spans");
  const [hoveredCol, setHoveredCol] = useState<number | null>(null);
  const [copiedKey, setCopiedKey] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [savedDirectory, setSavedDirectory] = useState<string | null>(null);

  const result = useMemo(() => solveLayoutGrid(spec), [spec]);

  const copyWithFeedback = async (key: string, text: string, label: string) => {
    try {
      if (isTauriRuntime()) {
        await copyClipboardText(text);
      } else {
        await navigator.clipboard.writeText(text);
      }
      setCopiedKey(key);
      window.setTimeout(() => setCopiedKey((cur) => (cur === key ? null : cur)), 1800);
      onNotify(label);
    } catch {
      onNotify("复制失败，请检查系统剪贴板权限");
    }
  };

  const exportFile = async (format: "jsx" | "svg") => {
    const contents = format === "jsx"
      ? exportIllustratorJsx(spec, result)
      : exportGridSvg(spec, result);
    if (!isTauriRuntime()) {
      downloadTextFile(
        `grid-${spec.width}x${spec.height}${spec.unit}-${spec.columns}x${spec.rows}.${format}`,
        contents,
        format === "jsx" ? "text/javascript;charset=utf-8" : "image/svg+xml;charset=utf-8"
      );
      return;
    }
    setSaving(true);
    try {
      const directory = await saveLayoutGridExport(format, contents);
      if (directory) {
        setSavedDirectory(directory);
        onNotify(`已保存 .${format} 文件`);
      }
    } catch {
      await copyWithFeedback(format, contents, `保存失败，.${format} 内容已复制`);
    } finally {
      setSaving(false);
    }
  };

  const applyPreset = (id: string) => {
    const found = GRID_CANVAS_PRESETS.find((p) => p.id === id);
    if (!found) return;
    setPresetId(id);
    setMarginCanon(found.marginCanon);
    setSpec(buildSpecFromPreset(found));
  };

  const applyMarginCanon = (canon: MarginCanonId) => {
    const m = computeMarginCanon(spec.width, spec.height, canon);
    setMarginCanon(canon);
    setSpec((prev) => ({
      ...prev,
      marginTop: m.top,
      marginBottom: m.bottom,
      marginLeft: m.left,
      marginRight: m.right,
    }));
  };

  const updateNum = (field: keyof LayoutGridSpec, raw: string) => {
    const val = Number(raw);
    if (!Number.isFinite(val)) return;
    if (
      field === "marginTop" ||
      field === "marginBottom" ||
      field === "marginLeft" ||
      field === "marginRight"
    ) {
      setMarginCanon("custom");
    }
    setSpec((prev) => ({ ...prev, [field]: val }));
  };

  const handleUnitChange = (nextUnit: GridUnit) => {
    setSpec((prev) => ({
      ...prev,
      unit: nextUnit,
      bleed: nextUnit === "mm" ? 3 : 0,
      dpi: nextUnit === "mm" ? 300 : 72,
    }));
  };

  // SVG viewport math (keep trim + bleed centered with clean breathing room)
  const bleedPad = Math.max(0, spec.bleed);
  const totalW = spec.width + bleedPad * 2;
  const totalH = spec.height + bleedPad * 2;
  const strokeUnit = Math.max(totalW, totalH) * 0.0024;
  const baselineYs = useMemo(() => {
    if (!showBaselineLines || !result.valid || result.baseline.step <= 0) return [];
    const lines: number[] = [];
    const step = result.baseline.step;
    const maxLines = Math.min(90, Math.floor(result.typeArea.height / step));
    for (let i = 1; i <= maxLines; i += 1) {
      lines.push(round2(result.typeArea.y + i * step));
    }
    return lines;
  }, [showBaselineLines, result]);

  const u = spec.unit;

  return (
    <div className="space-y-4">
      {/* Header & Canvas Presets */}
      <section className="apple-group-padded space-y-3 p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Grid2x2 className="h-4 w-4 text-[var(--apple-blue-ink)]" strokeWidth={2} />
            <span className="text-[13.5px] font-semibold text-[var(--ink-primary)]">
              版面网格系统分割计算器
            </span>
            <span className="rounded-full bg-[var(--bg-pill-search)] px-2 py-0.5 font-mono text-[11px] text-[var(--ink-secondary)]">
              {result.aspectRatioLabel}
            </span>
          </div>
          <div className="flex flex-wrap items-center gap-1.5">
            <button
              type="button"
              onClick={() => {
                applyMarginCanon("van_de_graaf_9");
                setSpec((prev) => ({
                  ...prev,
                  columns: 3,
                  rows: 4,
                  compoundColumns: 0,
                  baselineEnabled: true,
                }));
              }}
              className="apple-btn apple-btn-secondary h-7 px-2.5 text-[11.5px]"
            >
              范德格拉夫典籍
            </button>
            <button
              type="button"
              onClick={() =>
                setSpec((prev) => ({
                  ...prev,
                  columns: 6,
                  rows: 4,
                  compoundColumns: 0,
                  baselineEnabled: true,
                  rowGutterLines: 1,
                }))
              }
              className="apple-btn apple-btn-secondary h-7 px-2.5 text-[11.5px]"
            >
              瑞士模块基线
            </button>
            <button
              type="button"
              onClick={() =>
                setSpec((prev) => ({
                  ...prev,
                  columns: 4,
                  rows: 5,
                  compoundColumns: 3,
                }))
              }
              className="apple-btn apple-btn-secondary h-7 px-2.5 text-[11.5px]"
            >
              <Layers className="h-3 w-3" />
              <span>3+4 复合网格</span>
            </button>
          </div>
        </div>

        {/* Grouped Canvas Presets */}
        <div className="flex flex-wrap gap-1.5">
          {GRID_CANVAS_PRESETS.map((preset) => {
            const active = preset.id === presetId;
            return (
              <button
                key={preset.id}
                type="button"
                onClick={() => applyPreset(preset.id)}
                className={`rounded-full px-2.5 py-1 text-[11.5px] font-medium transition-colors ${
                  active
                    ? "bg-[var(--apple-blue)] text-white"
                    : "bg-[var(--bg-pill-search)] text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]"
                }`}
              >
                {preset.name}
              </button>
            );
          })}
        </div>
      </section>

      {/* Main Split Studio */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
        {/* Left: Controls */}
        <section className="space-y-3 lg:col-span-5">
          {/* Format & Units */}
          <div className="apple-group-padded space-y-3 p-3.5">
            <div className="flex items-center justify-between">
              <span className="text-[12px] font-semibold text-[var(--ink-secondary)]">
                画布尺寸与印前参数
              </span>
              <div className="inline-flex rounded-[8px] bg-[var(--bg-pill-search)] p-0.5">
                {(["mm", "px", "pt"] as GridUnit[]).map((unitOpt) => (
                  <button
                    key={unitOpt}
                    type="button"
                    onClick={() => handleUnitChange(unitOpt)}
                    className={`rounded-[6px] px-2 py-0.5 font-mono text-[11px] font-medium transition-colors ${
                      spec.unit === unitOpt
                        ? "bg-[var(--bg-group)] text-[var(--ink-primary)] shadow-xs"
                        : "text-[var(--ink-muted)] hover:text-[var(--ink-primary)]"
                    }`}
                  >
                    {unitOpt}
                  </button>
                ))}
              </div>
            </div>

            <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
              <label className="space-y-1">
                <span className="block text-[11px] text-[var(--ink-muted)]">宽 ({u})</span>
                <input
                  type="number"
                  min={10}
                  step="any"
                  value={spec.width}
                  onChange={(e) => updateNum("width", e.target.value)}
                  className="apple-input h-8 w-full px-2 font-mono text-[12.5px]"
                />
              </label>
              <label className="space-y-1">
                <span className="block text-[11px] text-[var(--ink-muted)]">高 ({u})</span>
                <input
                  type="number"
                  min={10}
                  step="any"
                  value={spec.height}
                  onChange={(e) => updateNum("height", e.target.value)}
                  className="apple-input h-8 w-full px-2 font-mono text-[12.5px]"
                />
              </label>
              <label className="space-y-1">
                <span className="block text-[11px] text-[var(--ink-muted)]">出血 ({u})</span>
                <input
                  type="number"
                  min={0}
                  step="0.5"
                  value={spec.bleed}
                  onChange={(e) => updateNum("bleed", e.target.value)}
                  className="apple-input h-8 w-full px-2 font-mono text-[12.5px]"
                />
              </label>
              <label className="space-y-1">
                <span className="block text-[11px] text-[var(--ink-muted)]">DPI</span>
                <input
                  type="number"
                  min={36}
                  max={1200}
                  value={spec.dpi}
                  onChange={(e) => updateNum("dpi", e.target.value)}
                  className="apple-input h-8 w-full px-2 font-mono text-[12.5px]"
                />
              </label>
            </div>
          </div>

          {/* Classical Margin Canons */}
          <div className="apple-group-padded space-y-2.5 p-3.5">
            <div className="flex items-center justify-between">
              <span className="text-[12px] font-semibold text-[var(--ink-secondary)]">
                页边距法则（天头 · 地脚 · 订口 · 切口）
              </span>
            </div>
            <div className="flex flex-wrap gap-1.5">
              {MARGIN_CANON_BUTTONS.map((btn) => (
                <button
                  key={btn.id}
                  type="button"
                  title={btn.hint}
                  onClick={() => applyMarginCanon(btn.id)}
                  className={`rounded-[7px] px-2 py-1 text-[11px] font-medium transition-colors ${
                    marginCanon === btn.id
                      ? "bg-[var(--apple-blue)] text-white"
                      : "bg-[var(--bg-pill-search)] text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]"
                  }`}
                >
                  {btn.label}
                </button>
              ))}
            </div>
            <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
              <label className="space-y-1">
                <span className="block text-[11px] text-[var(--ink-muted)]">天头 上</span>
                <input
                  type="number"
                  min={0}
                  step="0.5"
                  value={spec.marginTop}
                  onChange={(e) => updateNum("marginTop", e.target.value)}
                  className="apple-input h-8 w-full px-2 font-mono text-[12.5px]"
                />
              </label>
              <label className="space-y-1">
                <span className="block text-[11px] text-[var(--ink-muted)]">
                  地脚 下
                  {result.baseline.enabled && result.baseline.bottomAdjustment > 0
                    ? ` (+${result.baseline.bottomAdjustment})`
                    : ""}
                </span>
                <input
                  type="number"
                  min={0}
                  step="0.5"
                  value={spec.marginBottom}
                  onChange={(e) => updateNum("marginBottom", e.target.value)}
                  className="apple-input h-8 w-full px-2 font-mono text-[12.5px]"
                />
              </label>
              <label className="space-y-1">
                <span className="block text-[11px] text-[var(--ink-muted)]">订口 左</span>
                <input
                  type="number"
                  min={0}
                  step="0.5"
                  value={spec.marginLeft}
                  onChange={(e) => updateNum("marginLeft", e.target.value)}
                  className="apple-input h-8 w-full px-2 font-mono text-[12.5px]"
                />
              </label>
              <label className="space-y-1">
                <span className="block text-[11px] text-[var(--ink-muted)]">切口 右</span>
                <input
                  type="number"
                  min={0}
                  step="0.5"
                  value={spec.marginRight}
                  onChange={(e) => updateNum("marginRight", e.target.value)}
                  className="apple-input h-8 w-full px-2 font-mono text-[12.5px]"
                />
              </label>
            </div>
          </div>

          {/* Columns, Rows & Compound Grid */}
          <div className="apple-group-padded space-y-2.5 p-3.5">
            <span className="block text-[12px] font-semibold text-[var(--ink-secondary)]">
              栏数、行数与复合叠加
            </span>
            <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
              <label className="space-y-1">
                <span className="block text-[11px] text-[var(--ink-muted)]">列数 (Cols)</span>
                <input
                  type="number"
                  min={1}
                  max={24}
                  value={spec.columns}
                  onChange={(e) => updateNum("columns", e.target.value)}
                  className="apple-input h-8 w-full px-2 font-mono text-[12.5px]"
                />
              </label>
              <label className="space-y-1">
                <span className="block text-[11px] text-[var(--ink-muted)]">列槽 ({u})</span>
                <input
                  type="number"
                  min={0}
                  step="0.5"
                  value={spec.columnGutter}
                  onChange={(e) => updateNum("columnGutter", e.target.value)}
                  className="apple-input h-8 w-full px-2 font-mono text-[12.5px]"
                />
              </label>
              <label className="space-y-1">
                <span className="block text-[11px] text-[var(--ink-muted)]">行数 (Rows)</span>
                <input
                  type="number"
                  min={1}
                  max={24}
                  value={spec.rows}
                  onChange={(e) => updateNum("rows", e.target.value)}
                  className="apple-input h-8 w-full px-2 font-mono text-[12.5px]"
                />
              </label>
              <label className="space-y-1">
                <span className="block text-[11px] text-[var(--ink-muted)]">
                  行槽 ({u})
                </span>
                <input
                  type="number"
                  min={0}
                  step="0.5"
                  disabled={spec.baselineEnabled}
                  value={
                    spec.baselineEnabled ? result.effectiveRowGutter : spec.rowGutter
                  }
                  onChange={(e) => updateNum("rowGutter", e.target.value)}
                  className="apple-input h-8 w-full px-2 font-mono text-[12.5px] disabled:opacity-60"
                />
              </label>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--divider)] pt-2.5">
              <span className="text-[11.5px] text-[var(--ink-secondary)]">
                叠加复合网格列数（双色参考线）
              </span>
              <div className="inline-flex gap-1">
                {[0, 3, 4, 5, 6].map((cnt) => (
                  <button
                    key={cnt}
                    type="button"
                    onClick={() =>
                      setSpec((prev) => ({ ...prev, compoundColumns: cnt }))
                    }
                    className={`rounded-[6px] px-2 py-0.5 font-mono text-[11px] font-medium transition-colors ${
                      spec.compoundColumns === cnt
                        ? "bg-[var(--apple-orange)] text-white"
                        : "bg-[var(--bg-pill-search)] text-[var(--ink-secondary)]"
                    }`}
                  >
                    {cnt === 0 ? "关闭" : `${cnt}栏`}
                  </button>
                ))}
              </div>
            </div>
          </div>

          {/* Swiss Baseline Grid + Overlays */}
          <div className="apple-group-padded space-y-2.5 p-3.5">
            <div className="flex items-center justify-between">
              <div>
                <p className="text-[12px] font-semibold text-[var(--ink-primary)]">
                  瑞士基线网格对齐（Josef Müller-Brockmann）
                </p>
                <p className="text-[11px] text-[var(--ink-muted)]">
                  锁定模块高与行槽为正文行距整数倍，余数自动归入地脚
                </p>
              </div>
              <AppleSwitch
                checked={spec.baselineEnabled}
                onChange={(checked) =>
                  setSpec((prev) => ({ ...prev, baselineEnabled: checked }))
                }
                aria-label="开启瑞士基线网格对齐"
              />
            </div>

            <div className="grid grid-cols-3 gap-2">
              <label className="space-y-1">
                <span className="block text-[11px] text-[var(--ink-muted)]">
                  基线步进 L ({u})
                </span>
                <input
                  type="number"
                  min={0.5}
                  step="0.1"
                  value={spec.baselineStep}
                  onChange={(e) => updateNum("baselineStep", e.target.value)}
                  className="apple-input h-8 w-full px-2 font-mono text-[12px]"
                />
              </label>
              <label className="space-y-1">
                <span className="block text-[11px] text-[var(--ink-muted)]">
                  行槽占行数 (g)
                </span>
                <input
                  type="number"
                  min={0}
                  max={4}
                  value={spec.rowGutterLines}
                  onChange={(e) => updateNum("rowGutterLines", e.target.value)}
                  className="apple-input h-8 w-full px-2 font-mono text-[12px]"
                />
              </label>
              <label className="space-y-1">
                <span className="block text-[11px] text-[var(--ink-muted)]">
                  正文字号 ({u === "px" ? "px" : "pt"})
                </span>
                <input
                  type="number"
                  min={5}
                  max={72}
                  step="0.5"
                  value={spec.bodyFontSize}
                  onChange={(e) => updateNum("bodyFontSize", e.target.value)}
                  className="apple-input h-8 w-full px-2 font-mono text-[12px]"
                />
              </label>
            </div>

            <div className="flex flex-wrap items-center gap-2 border-t border-[var(--divider)] pt-2">
              <button
                type="button"
                onClick={() =>
                  setSpec((prev) => ({
                    ...prev,
                    showGoldenOverlay: !prev.showGoldenOverlay,
                  }))
                }
                className={`rounded-full px-2.5 py-1 text-[11px] font-medium transition-colors ${
                  spec.showGoldenOverlay
                    ? "bg-[#AF52DE] text-white"
                    : "bg-[var(--bg-pill-search)] text-[var(--ink-secondary)]"
                }`}
              >
                黄金分割 (1:1.618)
              </button>
              <button
                type="button"
                onClick={() =>
                  setSpec((prev) => ({
                    ...prev,
                    showThirdsOverlay: !prev.showThirdsOverlay,
                  }))
                }
                className={`rounded-full px-2.5 py-1 text-[11px] font-medium transition-colors ${
                  spec.showThirdsOverlay
                    ? "bg-[var(--apple-teal)] text-white"
                    : "bg-[var(--bg-pill-search)] text-[var(--ink-secondary)]"
                }`}
              >
                三分法辅助线
              </button>
              <button
                type="button"
                onClick={() => setShowBaselineLines((v) => !v)}
                className={`rounded-full px-2.5 py-1 text-[11px] font-medium transition-colors ${
                  showBaselineLines
                    ? "bg-[var(--apple-blue)]/15 text-[var(--apple-blue-ink)]"
                    : "bg-[var(--bg-pill-search)] text-[var(--ink-muted)]"
                }`}
              >
                基线预览线
              </button>
            </div>
          </div>
        </section>

        {/* Right: Interactive Visual Preview + Metrics + Exports */}
        <section className="space-y-3 lg:col-span-7">
          {result.warning && (
            <div className="rounded-[12px] border border-[var(--apple-orange)]/35 bg-[var(--apple-orange)]/10 px-3.5 py-2.5 text-[12px] text-[var(--apple-orange)]">
              {result.warning}
            </div>
          )}

          {/* Core Summary KPIs */}
          <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
            <div className="apple-group-padded p-3">
              <p className="text-[11px] text-[var(--ink-muted)]">单栏宽度</p>
              <p className="mt-1 font-mono text-[16px] font-semibold tabular-nums text-[var(--ink-primary)]">
                {result.columnWidth}
                <span className="ml-0.5 text-[11px] font-normal text-[var(--ink-muted)]">
                  {u}
                </span>
              </p>
              <p className="mt-0.5 font-mono text-[10.5px] text-[var(--ink-muted)]">
                {result.columnSpans[0]
                  ? `约 ${result.columnSpans[0].estimatedCjkChars} 汉字/栏`
                  : "--"}
              </p>
            </div>
            <div className="apple-group-padded p-3">
              <p className="text-[11px] text-[var(--ink-muted)]">单模块行高</p>
              <p className="mt-1 font-mono text-[16px] font-semibold tabular-nums text-[var(--ink-primary)]">
                {result.rowHeight}
                <span className="ml-0.5 text-[11px] font-normal text-[var(--ink-muted)]">
                  {u}
                </span>
              </p>
              <p className="mt-0.5 font-mono text-[10.5px] text-[var(--ink-muted)]">
                {result.baseline.enabled
                  ? `严格 ${result.baseline.linesPerRow} 行 · 共 ${result.baseline.totalLines} 行`
                  : `行槽 ${result.effectiveRowGutter}${u}`}
              </p>
            </div>
            <div className="apple-group-padded p-3">
              <p className="text-[11px] text-[var(--ink-muted)]">版心 Type Area</p>
              <p className="mt-1 font-mono text-[14.5px] font-semibold tabular-nums text-[var(--ink-primary)]">
                {result.typeArea.width}×{result.typeArea.height}
                <span className="ml-0.5 text-[10.5px] font-normal text-[var(--ink-muted)]">
                  {u}
                </span>
              </p>
              <p className="mt-0.5 font-mono text-[10.5px] text-[var(--ink-muted)]">
                面积占比 {result.typeArea.areaPercent}%
              </p>
            </div>
            <div className="apple-group-padded p-3">
              <p className="text-[11px] text-[var(--ink-muted)]">参考线总数</p>
              <p className="mt-1 font-mono text-[16px] font-semibold tabular-nums text-[var(--ink-primary)]">
                {result.verticalGuides.length + result.horizontalGuides.length}
                <span className="ml-0.5 text-[11px] font-normal text-[var(--ink-muted)]">
                  条
                </span>
              </p>
              <p className="mt-0.5 font-mono text-[10.5px] text-[var(--ink-muted)]">
                纵 {result.verticalGuides.length} · 横 {result.horizontalGuides.length}
              </p>
            </div>
          </div>

          {/* Live High-Precision SVG Canvas */}
          <div className="apple-group-padded space-y-2.5 p-4">
            <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] text-[var(--ink-muted)]">
              <div className="flex flex-wrap items-center gap-3">
                <span className="inline-flex items-center gap-1">
                  <span className="h-2.5 w-2.5 rounded-[2px] bg-[#007AFF]/35 ring-1 ring-[#007AFF]" />
                  主纵栏 ({spec.columns})
                </span>
                <span className="inline-flex items-center gap-1">
                  <span className="h-2.5 w-2.5 rounded-[2px] bg-[#34C759]/25 ring-1 ring-[#34C759]" />
                  模块行 ({spec.rows})
                </span>
                {result.compoundColumns.length > 0 && (
                  <span className="inline-flex items-center gap-1">
                    <span className="h-2.5 w-2.5 rounded-[2px] border border-dashed border-[#FF9500]" />
                    复合 {spec.compoundColumns} 栏
                  </span>
                )}
                {spec.bleed > 0 && (
                  <span className="inline-flex items-center gap-1">
                    <span className="h-2.5 w-2.5 rounded-[2px] border border-dashed border-[#FF3B30]" />
                    出血 +{spec.bleed}{u}
                  </span>
                )}
              </div>
              <span className="font-mono">
                {hoveredCol !== null && result.columns[hoveredCol]
                  ? `第 ${hoveredCol + 1} 栏：X ${result.columns[hoveredCol].start} → ${result.columns[hoveredCol].end}${u}`
                  : `悬停纵栏查看精确坐标`}
              </span>
            </div>

            <div className="flex min-h-[290px] items-center justify-center rounded-[12px] bg-[var(--bg-canvas-muted)] p-4">
              <svg
                viewBox={`0 0 ${totalW} ${totalH}`}
                className="max-h-[340px] w-auto max-w-full drop-shadow-sm"
                role="img"
                aria-label="版面网格实时预览图"
              >
                {/* Bleed box */}
                {bleedPad > 0 && (
                  <rect
                    x={0}
                    y={0}
                    width={totalW}
                    height={totalH}
                    fill="rgba(255, 59, 48, 0.04)"
                    stroke="#FF3B30"
                    strokeWidth={strokeUnit}
                    strokeDasharray={`${strokeUnit * 3.5} ${strokeUnit * 2.5}`}
                  />
                )}

                {/* Trim canvas */}
                <rect
                  x={bleedPad}
                  y={bleedPad}
                  width={spec.width}
                  height={spec.height}
                  fill="#FFFFFF"
                  stroke="#94A3B8"
                  strokeWidth={strokeUnit}
                />

                {/* Baseline lines */}
                {baselineYs.map((y, idx) => (
                  <line
                    key={`bl-${idx}`}
                    x1={bleedPad + result.typeArea.x}
                    y1={bleedPad + y}
                    x2={bleedPad + result.typeArea.x + result.typeArea.width}
                    y2={bleedPad + y}
                    stroke="#0EA5E9"
                    strokeOpacity={0.18}
                    strokeWidth={strokeUnit * 0.55}
                  />
                ))}

                {/* Row modules */}
                {result.rows.map((r) => (
                  <rect
                    key={`row-${r.index}`}
                    x={bleedPad + result.typeArea.x}
                    y={bleedPad + r.start}
                    width={result.typeArea.width}
                    height={r.size}
                    fill="#34C759"
                    fillOpacity={0.07}
                    stroke="#34C759"
                    strokeOpacity={0.45}
                    strokeWidth={strokeUnit * 0.75}
                  />
                ))}

                {/* Primary columns */}
                {result.columns.map((c, idx) => {
                  const isHover = hoveredCol === idx;
                  return (
                    <rect
                      key={`col-${c.index}`}
                      x={bleedPad + c.start}
                      y={bleedPad + result.typeArea.y}
                      width={c.size}
                      height={result.typeArea.height}
                      fill="#007AFF"
                      fillOpacity={isHover ? 0.24 : 0.11}
                      stroke="#007AFF"
                      strokeOpacity={isHover ? 0.9 : 0.5}
                      strokeWidth={strokeUnit * (isHover ? 1.1 : 0.75)}
                      onMouseEnter={() => setHoveredCol(idx)}
                      onMouseLeave={() => setHoveredCol(null)}
                      style={{ cursor: "crosshair" }}
                    />
                  );
                })}

                {/* Secondary compound columns */}
                {result.compoundColumns.map((c) => (
                  <rect
                    key={`cmp-${c.index}`}
                    x={bleedPad + c.start}
                    y={bleedPad + result.typeArea.y}
                    width={c.size}
                    height={result.typeArea.height}
                    fill="none"
                    stroke="#FF9500"
                    strokeOpacity={0.85}
                    strokeWidth={strokeUnit * 0.9}
                    strokeDasharray={`${strokeUnit * 3} ${strokeUnit * 2}`}
                    pointerEvents="none"
                  />
                ))}

                {/* Type Area Frame */}
                {result.valid && (
                  <rect
                    x={bleedPad + result.typeArea.x}
                    y={bleedPad + result.typeArea.y}
                    width={result.typeArea.width}
                    height={result.typeArea.height}
                    fill="none"
                    stroke="#FF2D55"
                    strokeOpacity={0.75}
                    strokeWidth={strokeUnit * 0.9}
                    pointerEvents="none"
                  />
                )}

                {/* Golden Section overlay */}
                {spec.showGoldenOverlay && (
                  <g pointerEvents="none">
                    {result.goldenGuides.vertical.map((x, idx) => (
                      <line
                        key={`gv-${idx}`}
                        x1={bleedPad + x}
                        y1={bleedPad}
                        x2={bleedPad + x}
                        y2={bleedPad + spec.height}
                        stroke="#AF52DE"
                        strokeWidth={strokeUnit}
                        strokeDasharray={`${strokeUnit * 3} ${strokeUnit * 2}`}
                      />
                    ))}
                    {result.goldenGuides.horizontal.map((y, idx) => (
                      <line
                        key={`gh-${idx}`}
                        x1={bleedPad}
                        y1={bleedPad + y}
                        x2={bleedPad + spec.width}
                        y2={bleedPad + y}
                        stroke="#AF52DE"
                        strokeWidth={strokeUnit}
                        strokeDasharray={`${strokeUnit * 3} ${strokeUnit * 2}`}
                      />
                    ))}
                  </g>
                )}

                {/* Rule of Thirds overlay */}
                {spec.showThirdsOverlay && (
                  <g pointerEvents="none">
                    {result.thirdsGuides.vertical.map((x, idx) => (
                      <line
                        key={`tv-${idx}`}
                        x1={bleedPad + x}
                        y1={bleedPad}
                        x2={bleedPad + x}
                        y2={bleedPad + spec.height}
                        stroke="#14B8A6"
                        strokeWidth={strokeUnit}
                        strokeDasharray={`${strokeUnit * 2} ${strokeUnit * 2}`}
                      />
                    ))}
                    {result.thirdsGuides.horizontal.map((y, idx) => (
                      <line
                        key={`th-${idx}`}
                        x1={bleedPad}
                        y1={bleedPad + y}
                        x2={bleedPad + spec.width}
                        y2={bleedPad + y}
                        stroke="#14B8A6"
                        strokeWidth={strokeUnit}
                        strokeDasharray={`${strokeUnit * 2} ${strokeUnit * 2}`}
                      />
                    ))}
                  </g>
                )}
              </svg>
            </div>

            {/* 4 Professional Design-Tool Export Actions */}
            <div className="flex flex-wrap items-center gap-2 pt-1">
              <button
                type="button"
                disabled={!result.valid || saving}
                onClick={() => void exportFile("jsx")}
                className="apple-btn apple-btn-primary h-8 px-3 text-[12px]"
              >
                {copiedKey === "jsx" ? (
                  <Check className="h-3.5 w-3.5" />
                ) : (
                  <FileCode2 className="h-3.5 w-3.5" />
                )}
                <span>导出 Illustrator .jsx 脚本</span>
              </button>

              <button
                type="button"
                disabled={!result.valid || saving}
                onClick={() => void exportFile("svg")}
                className="apple-btn apple-btn-secondary h-8 px-3 text-[12px]"
              >
                <Download className="h-3.5 w-3.5" />
                <span>导出矢量 .svg</span>
              </button>

              {savedDirectory && (
                <button
                  type="button"
                  onClick={() => void openPathInOs(savedDirectory).catch(() => onNotify("无法打开保存目录"))}
                  className="apple-btn apple-btn-secondary h-8 px-3 text-[12px]"
                >
                  <FolderOpen className="h-3.5 w-3.5" />
                  <span>打开所在文件夹</span>
                </button>
              )}

              <button
                type="button"
                disabled={!result.valid}
                onClick={() =>
                  void copyWithFeedback(
                    "css",
                    exportCssGridSnippet(spec, result),
                    "已复制 CSS Grid 网格样式代码"
                  )
                }
                className="apple-btn apple-btn-secondary h-8 px-3 text-[12px]"
              >
                {copiedKey === "css" ? (
                  <Check className="h-3.5 w-3.5 text-[var(--apple-green)]" />
                ) : (
                  <Code2 className="h-3.5 w-3.5" />
                )}
                <span>复制 CSS Grid</span>
              </button>

              <button
                type="button"
                disabled={!result.valid}
                onClick={() =>
                  void copyWithFeedback(
                    "sheet",
                    exportGuidesCoordinateSheet(spec, result),
                    "已复制参考线坐标与版面规格书（适用于 InDesign / PS）"
                  )
                }
                className="apple-btn apple-btn-secondary h-8 px-3 text-[12px]"
              >
                {copiedKey === "sheet" ? (
                  <Check className="h-3.5 w-3.5 text-[var(--apple-green)]" />
                ) : (
                  <ListChecks className="h-3.5 w-3.5" />
                )}
                <span>复制参考线坐标表</span>
              </button>
            </div>
          </div>

          {/* Reference Tables: Column Spans / Karl Gerstner 58 / Guide Coordinates */}
          <div className="apple-group-padded space-y-2.5 p-3.5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="inline-flex rounded-[8px] bg-[var(--bg-pill-search)] p-0.5">
                {(
                  [
                    { id: "spans", label: "跨栏宽度 & 中文行长" },
                    { id: "gerstner", label: "Gerstner 58 复合表" },
                    { id: "guides", label: "X / Y 参考线坐标" },
                  ] as Array<{ id: TableTab; label: string }>
                ).map((t) => (
                  <button
                    key={t.id}
                    type="button"
                    onClick={() => setTableTab(t.id)}
                    className={`rounded-[6px] px-2.5 py-1 text-[11.5px] font-medium transition-colors ${
                      tableTab === t.id
                        ? "bg-[var(--bg-group)] text-[var(--ink-primary)] shadow-xs"
                        : "text-[var(--ink-muted)] hover:text-[var(--ink-primary)]"
                    }`}
                  >
                    {t.label}
                  </button>
                ))}
              </div>
              <span className="inline-flex items-center gap-1 text-[11px] text-[var(--ink-muted)]">
                <BookOpen className="h-3 w-3" />
                <span>已接入内置 AI 网格知识库</span>
              </span>
            </div>

            {tableTab === "spans" && (
              <div className="grid grid-cols-2 gap-1.5 sm:grid-cols-3">
                {result.columnSpans.map((span) => (
                  <button
                    key={span.span}
                    type="button"
                    onClick={() =>
                      void copyWithFeedback(
                        `span-${span.span}`,
                        `${span.width}${u}`,
                        `已复制 ${span.span} 栏宽度：${span.width}${u}`
                      )
                    }
                    className="flex flex-col items-start rounded-[9px] bg-[var(--bg-canvas-muted)] px-2.5 py-2 text-left transition-colors hover:bg-[var(--bg-row-hover)]"
                  >
                    <div className="flex w-full items-center justify-between text-[11px] text-[var(--ink-muted)]">
                      <span>{span.span} 栏宽</span>
                      <Copy className="h-2.5 w-2.5 opacity-60" />
                    </div>
                    <span className="mt-0.5 font-mono text-[13px] font-semibold text-[var(--ink-primary)]">
                      {span.width}
                      {u}
                    </span>
                    <span className="font-mono text-[10.5px] text-[var(--ink-muted)]">
                      {span.widthPx}px · ≈{span.estimatedCjkChars}字
                    </span>
                  </button>
                ))}
              </div>
            )}

            {tableTab === "gerstner" && (
              <div className="space-y-2">
                <p className="text-[11.5px] text-[var(--ink-muted)]">
                  Karl Gerstner《Capital》58 单位程序网格：当前版心基准单位{" "}
                  <span className="font-mono text-[var(--ink-primary)]">
                    1u = {result.gerstner58.baseUnit}
                    {u}
                  </span>
                  ，恒定栏槽{" "}
                  <span className="font-mono text-[var(--ink-primary)]">
                    2u = {result.gerstner58.gutter}
                    {u}
                  </span>
                  （点击任意方案一键套用）：
                </p>
                <div className="grid grid-cols-1 gap-1.5 sm:grid-cols-5">
                  {result.gerstner58.layouts.map((row) => (
                    <button
                      key={row.columns}
                      type="button"
                      onClick={() =>
                        setSpec((prev) => ({
                          ...prev,
                          columns: row.columns,
                          columnGutter: row.gutterWidth,
                        }))
                      }
                      className="flex flex-col items-start rounded-[9px] bg-[var(--bg-canvas-muted)] px-2.5 py-2 text-left transition-colors hover:bg-[var(--apple-blue)]/10"
                    >
                      <span className="inline-flex items-center gap-1 text-[11.5px] font-semibold text-[var(--ink-primary)]">
                        <Sparkles className="h-3 w-3 text-[var(--apple-blue-ink)]" />
                        {row.columns} 栏
                      </span>
                      <span className="mt-0.5 font-mono text-[12px] text-[var(--ink-primary)]">
                        {row.colWidth}
                        {u}
                      </span>
                      <span className="font-mono text-[10px] text-[var(--ink-muted)]">
                        {row.colUnits}u · 槽 {row.gutterUnits}u
                      </span>
                    </button>
                  ))}
                </div>
              </div>
            )}

            {tableTab === "guides" && (
              <div className="space-y-2 font-mono text-[11.5px]">
                <div className="rounded-[9px] bg-[var(--bg-canvas-muted)] p-2.5">
                  <p className="mb-1 font-sans text-[11px] font-medium text-[var(--ink-secondary)]">
                    垂直参考线 X ({result.verticalGuides.length} 条)
                  </p>
                  <p className="break-words leading-relaxed text-[var(--ink-primary)]">
                    {result.verticalGuides.map((v) => `${v}${u}`).join(" · ") || "--"}
                  </p>
                </div>
                <div className="rounded-[9px] bg-[var(--bg-canvas-muted)] p-2.5">
                  <p className="mb-1 font-sans text-[11px] font-medium text-[var(--ink-secondary)]">
                    水平参考线 Y ({result.horizontalGuides.length} 条)
                  </p>
                  <p className="break-words leading-relaxed text-[var(--ink-primary)]">
                    {result.horizontalGuides.map((v) => `${v}${u}`).join(" · ") || "--"}
                  </p>
                </div>
              </div>
            )}
          </div>
        </section>
      </div>
    </div>
  );
}
