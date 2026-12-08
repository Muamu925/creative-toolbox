export type GridUnit = "mm" | "px" | "pt";

export type MarginCanonId =
  | "custom"
  | "van_de_graaf_9"
  | "twelfths_12"
  | "swiss_asymmetric"
  | "cjk_adhesive"
  | "uniform";

export interface GridCanvasPreset {
  id: string;
  category: "印刷出版" | "社媒视觉" | "界面设计";
  name: string;
  width: number;
  height: number;
  unit: GridUnit;
  dpi: number;
  bleed: number;
  columns: number;
  rows: number;
  columnGutter: number;
  rowGutter: number;
  marginCanon: MarginCanonId;
  baselineStep: number;
  bodyFontSize: number;
}

export interface LayoutGridSpec {
  width: number;
  height: number;
  unit: GridUnit;
  dpi: number;
  bleed: number;
  marginTop: number;
  marginBottom: number;
  marginLeft: number;
  marginRight: number;
  columns: number;
  rows: number;
  columnGutter: number;
  rowGutter: number;
  /** Optional secondary column count for compound grid overlay (e.g. 3 over 4). 0 = off. */
  compoundColumns: number;
  /** Josef Müller-Brockmann baseline grid vertical snap. */
  baselineEnabled: boolean;
  /** Baseline leading step in current `unit`. */
  baselineStep: number;
  /** Row gutter height in baseline lines when baselineEnabled is true (typically 1 or 2). */
  rowGutterLines: number;
  /** Body text font size (in pt for mm/pt canvases, px for px canvases) for CJK measure estimation. */
  bodyFontSize: number;
  showGoldenOverlay: boolean;
  showThirdsOverlay: boolean;
}

export interface GridSpanInterval {
  index: number;
  start: number;
  end: number;
  size: number;
}

export interface ColumnSpanMetric {
  span: number;
  width: number;
  widthPx: number;
  estimatedCjkChars: number;
}

export interface Gerstner58Row {
  columns: number;
  colUnits: number;
  gutterUnits: number;
  colWidth: number;
  gutterWidth: number;
}

export interface BaselineSnapReport {
  enabled: boolean;
  step: number;
  totalLines: number;
  linesPerRow: number;
  gutterLines: number;
  snappedTypeHeight: number;
  bottomAdjustment: number;
}

export interface LayoutGridResult {
  valid: boolean;
  warning: string | null;
  aspectRatio: number;
  aspectRatioLabel: string;
  typeArea: {
    x: number;
    y: number;
    width: number;
    height: number;
    areaPercent: number;
  };
  effectiveMargins: {
    top: number;
    bottom: number;
    left: number;
    right: number;
  };
  columnWidth: number;
  rowHeight: number;
  effectiveRowGutter: number;
  columns: GridSpanInterval[];
  rows: GridSpanInterval[];
  compoundColumns: GridSpanInterval[];
  columnSpans: ColumnSpanMetric[];
  gerstner58: {
    baseUnit: number;
    gutter: number;
    layouts: Gerstner58Row[];
  };
  baseline: BaselineSnapReport;
  goldenGuides: {
    vertical: [number, number];
    horizontal: [number, number];
  };
  thirdsGuides: {
    vertical: [number, number];
    horizontal: [number, number];
  };
  verticalGuides: number[];
  horizontalGuides: number[];
}

export const MM_PER_INCH = 25.4;
export const PT_PER_INCH = 72;
export const PT_PER_MM = PT_PER_INCH / MM_PER_INCH; // 2.834645669...

export const GRID_CANVAS_PRESETS: GridCanvasPreset[] = [
  {
    id: "print-a4",
    category: "印刷出版",
    name: "A4 竖版 (ISO √2)",
    width: 210,
    height: 297,
    unit: "mm",
    dpi: 300,
    bleed: 3,
    columns: 6,
    rows: 4,
    columnGutter: 4,
    rowGutter: 4.23,
    marginCanon: "twelfths_12",
    baselineStep: 4.23, // 12pt
    bodyFontSize: 9.5,
  },
  {
    id: "print-classic-2-3",
    category: "印刷出版",
    name: "2:3 经典书籍 (160×240mm)",
    width: 160,
    height: 240,
    unit: "mm",
    dpi: 300,
    bleed: 3,
    columns: 3,
    rows: 4,
    columnGutter: 4,
    rowGutter: 4.59,
    marginCanon: "van_de_graaf_9",
    baselineStep: 4.59, // 13pt
    bodyFontSize: 9.5,
  },
  {
    id: "print-a3-poster",
    category: "印刷出版",
    name: "A3 瑞士海报 (297×420mm)",
    width: 297,
    height: 420,
    unit: "mm",
    dpi: 300,
    bleed: 3,
    columns: 8,
    rows: 6,
    columnGutter: 5,
    rowGutter: 5,
    marginCanon: "swiss_asymmetric",
    baselineStep: 5,
    bodyFontSize: 10.5,
  },
  {
    id: "print-a5-book",
    category: "印刷出版",
    name: "A5 中文胶装手册 (148×210mm)",
    width: 148,
    height: 210,
    unit: "mm",
    dpi: 300,
    bleed: 3,
    columns: 2,
    rows: 4,
    columnGutter: 5,
    rowGutter: 4.94,
    marginCanon: "cjk_adhesive",
    baselineStep: 4.94, // 14pt
    bodyFontSize: 9.5,
  },
  {
    id: "print-spread-a4",
    category: "印刷出版",
    name: "A4 画册跨页 (420×297mm)",
    width: 420,
    height: 297,
    unit: "mm",
    dpi: 300,
    bleed: 3,
    columns: 12,
    rows: 5,
    columnGutter: 5,
    rowGutter: 4.23,
    marginCanon: "swiss_asymmetric",
    baselineStep: 4.23,
    bodyFontSize: 9.5,
  },
  {
    id: "print-card",
    category: "印刷出版",
    name: "标准名片 (90×54mm)",
    width: 90,
    height: 54,
    unit: "mm",
    dpi: 300,
    bleed: 3,
    columns: 4,
    rows: 3,
    columnGutter: 2.5,
    rowGutter: 2.5,
    marginCanon: "uniform",
    baselineStep: 2.82, // 8pt
    bodyFontSize: 7.5,
  },
  {
    id: "social-xhs-3x4",
    category: "社媒视觉",
    name: "小红书 3:4 (1242×1660)",
    width: 1242,
    height: 1660,
    unit: "px",
    dpi: 72,
    bleed: 0,
    columns: 4,
    rows: 5,
    columnGutter: 28,
    rowGutter: 28,
    marginCanon: "swiss_asymmetric",
    baselineStep: 16,
    bodyFontSize: 32,
  },
  {
    id: "social-cover-4x3",
    category: "社媒视觉",
    name: "横版封面 4:3 (1600×1200)",
    width: 1600,
    height: 1200,
    unit: "px",
    dpi: 72,
    bleed: 0,
    columns: 6,
    rows: 4,
    columnGutter: 24,
    rowGutter: 24,
    marginCanon: "swiss_asymmetric",
    baselineStep: 16,
    bodyFontSize: 28,
  },
  {
    id: "social-9x16",
    category: "社媒视觉",
    name: "短视频竖屏 9:16 (1080×1920)",
    width: 1080,
    height: 1920,
    unit: "px",
    dpi: 72,
    bleed: 0,
    columns: 4,
    rows: 6,
    columnGutter: 24,
    rowGutter: 24,
    marginCanon: "swiss_asymmetric",
    baselineStep: 16,
    bodyFontSize: 30,
  },
  {
    id: "ui-web-1440",
    category: "界面设计",
    name: "Web 桌面端 12 栏 (1440×900)",
    width: 1440,
    height: 900,
    unit: "px",
    dpi: 72,
    bleed: 0,
    columns: 12,
    rows: 4,
    columnGutter: 24,
    rowGutter: 24,
    marginCanon: "uniform",
    baselineStep: 8,
    bodyFontSize: 16,
  },
  {
    id: "ui-mobile-390",
    category: "界面设计",
    name: "移动端 4 栏 (390×844)",
    width: 390,
    height: 844,
    unit: "px",
    dpi: 72,
    bleed: 0,
    columns: 4,
    rows: 6,
    columnGutter: 16,
    rowGutter: 16,
    marginCanon: "uniform",
    baselineStep: 8,
    bodyFontSize: 15,
  },
];

export function round2(v: number): number {
  return Math.round(v * 100) / 100;
}

export function unitToMm(value: number, unit: GridUnit, dpi: number): number {
  if (unit === "mm") return value;
  if (unit === "pt") return value / PT_PER_MM;
  return (value / Math.max(36, dpi)) * MM_PER_INCH;
}

export function unitToPx(value: number, unit: GridUnit, dpi: number): number {
  if (unit === "px") return value;
  if (unit === "mm") return (value / MM_PER_INCH) * Math.max(36, dpi);
  return (value / PT_PER_INCH) * Math.max(36, dpi);
}

export function unitToPt(value: number, unit: GridUnit, dpi: number): number {
  if (unit === "pt") return value;
  if (unit === "mm") return value * PT_PER_MM;
  return (value / Math.max(36, dpi)) * PT_PER_INCH;
}

/**
 * Applies classical graphic design margin canons to a given page size:
 * - Van de Graaf / Villard de Honnecourt / Jan Tschichold 9ths (1/9 inner, 1/9 top, 2/9 outer, 2/9 bottom)
 * - Twelfths division (1/12 inner, 1/12 top, 2/12 outer, 2/12 bottom)
 * - Swiss asymmetric (generous bottom foot margin)
 * - W3C CLREQ CJK adhesive binding (wider spine/inner margin + taller bottom margin)
 */
export function computeMarginCanon(
  width: number,
  height: number,
  canon: MarginCanonId
): { top: number; bottom: number; left: number; right: number } {
  const shortEdge = Math.min(width, height);
  switch (canon) {
    case "van_de_graaf_9":
      return {
        left: round2(width / 9),
        top: round2(height / 9),
        right: round2((width * 2) / 9),
        bottom: round2((height * 2) / 9),
      };
    case "twelfths_12":
      return {
        left: round2(width / 12),
        top: round2(height / 12),
        right: round2((width * 2) / 12),
        bottom: round2((height * 2) / 12),
      };
    case "swiss_asymmetric": {
      const side = round2(shortEdge * 0.068);
      return {
        left: side,
        right: side,
        top: side,
        bottom: round2(shortEdge * 0.115),
      };
    }
    case "cjk_adhesive":
      return {
        left: round2(width * 0.135),
        right: round2(width * 0.105),
        top: round2(height * 0.095),
        bottom: round2(height * 0.125),
      };
    case "uniform":
    default: {
      const m = round2(shortEdge * 0.055);
      return { top: m, bottom: m, left: m, right: m };
    }
  }
}

export function buildSpecFromPreset(preset: GridCanvasPreset): LayoutGridSpec {
  const margins = computeMarginCanon(
    preset.width,
    preset.height,
    preset.marginCanon
  );
  return {
    width: preset.width,
    height: preset.height,
    unit: preset.unit,
    dpi: preset.dpi,
    bleed: preset.bleed,
    marginTop: margins.top,
    marginBottom: margins.bottom,
    marginLeft: margins.left,
    marginRight: margins.right,
    columns: preset.columns,
    rows: preset.rows,
    columnGutter: preset.columnGutter,
    rowGutter: preset.rowGutter,
    compoundColumns: 0,
    baselineEnabled: preset.unit === "mm",
    baselineStep: preset.baselineStep,
    rowGutterLines: 1,
    bodyFontSize: preset.bodyFontSize,
    showGoldenOverlay: false,
    showThirdsOverlay: false,
  };
}

export function identifyAspectRatioLabel(width: number, height: number): string {
  if (width <= 0 || height <= 0) return "--";
  const ratio = Math.max(width, height) / Math.min(width, height);
  const orientation = width > height ? "横版" : width < height ? "竖版" : "正方";
  const canons: Array<{ val: number; label: string }> = [
    { val: 1.0, label: "1:1 正方" },
    { val: 4 / 3, label: "3:4 四度比例" },
    { val: Math.SQRT2, label: "1:√2 (ISO 216 / DIN)" },
    { val: 1.5, label: "2:3 经典书籍比例" },
    { val: 1.6, label: "16:10 宽画幅" },
    { val: 1.6180339, label: "1:φ 黄金分割 (1.618)" },
    { val: Math.sqrt(3), label: "1:√3 根号三矩形" },
    { val: 16 / 9, label: "9:16 宽屏标准" },
  ];
  for (const c of canons) {
    if (Math.abs(ratio - c.val) <= 0.025) {
      return `${c.label} · ${orientation}`;
    }
  }
  return `1:${ratio.toFixed(3)} · ${orientation}`;
}

function buildIntervals(
  origin: number,
  count: number,
  cellSize: number,
  gutter: number
): GridSpanInterval[] {
  const list: GridSpanInterval[] = [];
  for (let i = 0; i < count; i += 1) {
    const start = origin + i * (cellSize + gutter);
    const end = start + cellSize;
    list.push({
      index: i + 1,
      start: round2(start),
      end: round2(end),
      size: round2(cellSize),
    });
  }
  return list;
}

function dedupeSorted(values: number[]): number[] {
  const sorted = [...values].map(round2).sort((a, b) => a - b);
  const out: number[] = [];
  for (const v of sorted) {
    if (out.length === 0 || Math.abs(v - out[out.length - 1]) > 0.01) {
      out.push(v);
    }
  }
  return out;
}

export function solveLayoutGrid(spec: LayoutGridSpec): LayoutGridResult {
  const width = Math.max(1, spec.width);
  const height = Math.max(1, spec.height);
  const cols = Math.max(1, Math.min(24, Math.round(spec.columns)));
  const rows = Math.max(1, Math.min(24, Math.round(spec.rows)));
  const colGutter = Math.max(0, spec.columnGutter);
  const rawRowGutter = Math.max(0, spec.rowGutter);
  const mLeft = Math.max(0, spec.marginLeft);
  const mRight = Math.max(0, spec.marginRight);
  const mTop = Math.max(0, spec.marginTop);
  const mBottomRaw = Math.max(0, spec.marginBottom);

  const typeWidth = width - mLeft - mRight;
  const rawTypeHeight = height - mTop - mBottomRaw;
  const aspectRatio = round2(Math.max(width, height) / Math.min(width, height));
  const aspectRatioLabel = identifyAspectRatioLabel(width, height);

  // Swiss baseline snap (Josef Müller-Brockmann equation)
  let effectiveRowGutter = rawRowGutter;
  let typeHeight = rawTypeHeight;
  let effectiveMarginBottom = mBottomRaw;
  let rowHeight = 0;
  const baselineStep = Math.max(0.5, spec.baselineStep);
  const gutterLines = Math.max(0, Math.min(6, Math.round(spec.rowGutterLines)));

  let totalLines = Math.floor(rawTypeHeight / baselineStep);
  let linesPerRow = 0;
  let bottomAdjustment = 0;

  if (spec.baselineEnabled && rawTypeHeight > 0) {
    effectiveRowGutter = gutterLines * baselineStep;
    const usableLinesForRows = totalLines - (rows - 1) * gutterLines;
    if (usableLinesForRows >= rows) {
      linesPerRow = Math.floor(usableLinesForRows / rows);
      rowHeight = linesPerRow * baselineStep;
      const snappedTypeHeight =
        (rows * linesPerRow + (rows - 1) * gutterLines) * baselineStep;
      bottomAdjustment = rawTypeHeight - snappedTypeHeight;
      typeHeight = snappedTypeHeight;
      effectiveMarginBottom = mBottomRaw + bottomAdjustment;
      totalLines = rows * linesPerRow + (rows - 1) * gutterLines;
    } else {
      rowHeight = (rawTypeHeight - (rows - 1) * effectiveRowGutter) / rows;
    }
  } else {
    rowHeight = (rawTypeHeight - (rows - 1) * effectiveRowGutter) / rows;
    if (baselineStep > 0 && rowHeight > 0) {
      linesPerRow = Math.floor(rowHeight / baselineStep);
    }
  }

  const columnWidth = (typeWidth - (cols - 1) * colGutter) / cols;
  let warning: string | null = null;
  let valid = true;

  if (typeWidth <= 0 || typeHeight <= 0) {
    valid = false;
    warning = "页边距之和超过画布尺寸，请调小边距或增大画布。";
  } else if (columnWidth <= 0) {
    valid = false;
    warning = "列槽总宽超过版心宽度，请减少列数或调小列槽。";
  } else if (rowHeight <= 0) {
    valid = false;
    warning = "行槽总高超过版心高度，请减少行数、调小行槽或基线步进。";
  }

  const colIntervals = valid ? buildIntervals(mLeft, cols, columnWidth, colGutter) : [];
  const rowIntervals = valid
    ? buildIntervals(mTop, rows, rowHeight, effectiveRowGutter)
    : [];

  // Optional secondary compound grid columns
  const compoundCount =
    spec.compoundColumns >= 2 && spec.compoundColumns <= 24 && spec.compoundColumns !== cols
      ? Math.round(spec.compoundColumns)
      : 0;
  let compoundIntervals: GridSpanInterval[] = [];
  if (valid && compoundCount > 0) {
    const cWidth = (typeWidth - (compoundCount - 1) * colGutter) / compoundCount;
    if (cWidth > 0) {
      compoundIntervals = buildIntervals(mLeft, compoundCount, cWidth, colGutter);
    }
  }

  // Span table (1..cols) with pixel conversion & W3C CLREQ CJK characters/line estimate
  const fontSizeInCanvasUnit =
    spec.unit === "px"
      ? Math.max(4, spec.bodyFontSize)
      : spec.unit === "pt"
        ? Math.max(4, spec.bodyFontSize)
        : Math.max(4, spec.bodyFontSize) / PT_PER_MM;

  const columnSpans: ColumnSpanMetric[] = valid
    ? Array.from({ length: cols }, (_, idx) => {
        const span = idx + 1;
        const w = span * columnWidth + (span - 1) * colGutter;
        return {
          span,
          width: round2(w),
          widthPx: Math.round(unitToPx(w, spec.unit, spec.dpi)),
          estimatedCjkChars: Math.max(1, Math.floor(w / fontSizeInCanvasUnit)),
        };
      })
    : [];

  // Karl Gerstner 58-unit compound grid breakdown on current typeWidth
  const gBaseUnit = valid ? typeWidth / 58 : 0;
  const gGutter = gBaseUnit * 2;
  const gerstnerDefs: Array<{ columns: number; colUnits: number }> = [
    { columns: 2, colUnits: 28 },
    { columns: 3, colUnits: 18 },
    { columns: 4, colUnits: 13 },
    { columns: 5, colUnits: 10 },
    { columns: 6, colUnits: 8 },
  ];
  const gerstnerLayouts: Gerstner58Row[] = gerstnerDefs.map((d) => ({
    columns: d.columns,
    colUnits: d.colUnits,
    gutterUnits: 2,
    colWidth: round2(d.colUnits * gBaseUnit),
    gutterWidth: round2(gGutter),
  }));

  const phiInv = 0.61803398875;
  const goldenGuides = {
    vertical: [round2(width * (1 - phiInv)), round2(width * phiInv)] as [
      number,
      number,
    ],
    horizontal: [round2(height * (1 - phiInv)), round2(height * phiInv)] as [
      number,
      number,
    ],
  };
  const thirdsGuides = {
    vertical: [round2(width / 3), round2((width * 2) / 3)] as [number, number],
    horizontal: [round2(height / 3), round2((height * 2) / 3)] as [number, number],
  };

  const vGuides: number[] = [];
  const hGuides: number[] = [];
  if (valid) {
    vGuides.push(mLeft, width - mRight);
    for (const c of colIntervals) {
      vGuides.push(c.start, c.end);
    }
    for (const c of compoundIntervals) {
      vGuides.push(c.start, c.end);
    }
    hGuides.push(mTop, mTop + typeHeight);
    for (const r of rowIntervals) {
      hGuides.push(r.start, r.end);
    }
    if (spec.showGoldenOverlay) {
      vGuides.push(...goldenGuides.vertical);
      hGuides.push(...goldenGuides.horizontal);
    }
    if (spec.showThirdsOverlay) {
      vGuides.push(...thirdsGuides.vertical);
      hGuides.push(...thirdsGuides.horizontal);
    }
  }

  return {
    valid,
    warning,
    aspectRatio,
    aspectRatioLabel,
    typeArea: {
      x: round2(mLeft),
      y: round2(mTop),
      width: round2(Math.max(0, typeWidth)),
      height: round2(Math.max(0, typeHeight)),
      areaPercent:
        valid && width * height > 0
          ? round2(((typeWidth * typeHeight) / (width * height)) * 100)
          : 0,
    },
    effectiveMargins: {
      top: round2(mTop),
      bottom: round2(effectiveMarginBottom),
      left: round2(mLeft),
      right: round2(mRight),
    },
    columnWidth: round2(Math.max(0, columnWidth)),
    rowHeight: round2(Math.max(0, rowHeight)),
    effectiveRowGutter: round2(effectiveRowGutter),
    columns: colIntervals,
    rows: rowIntervals,
    compoundColumns: compoundIntervals,
    columnSpans,
    gerstner58: {
      baseUnit: round2(gBaseUnit),
      gutter: round2(gGutter),
      layouts: gerstnerLayouts,
    },
    baseline: {
      enabled: spec.baselineEnabled,
      step: round2(baselineStep),
      totalLines: Math.max(0, totalLines),
      linesPerRow: Math.max(0, linesPerRow),
      gutterLines,
      snappedTypeHeight: round2(Math.max(0, typeHeight)),
      bottomAdjustment: round2(bottomAdjustment),
    },
    goldenGuides,
    thirdsGuides,
    verticalGuides: dedupeSorted(vGuides),
    horizontalGuides: dedupeSorted(hGuides),
  };
}

/**
 * Generates an Adobe Illustrator ExtendScript (.jsx) that builds exact guide lines
 * on the active artboard (using PostScript points and Illustrator's Y-up coordinate space).
 */
export function exportIllustratorJsx(
  spec: LayoutGridSpec,
  result: LayoutGridResult
): string {
  const toPt = (v: number) => round2(unitToPt(v, spec.unit, spec.dpi));
  const vPts = result.verticalGuides.map(toPt);
  const hPts = result.horizontalGuides.map(toPt);
  const bleedPt = toPt(Math.max(0, spec.bleed));
  const wPt = toPt(spec.width);
  const hPt = toPt(spec.height);

  return [
    "// 创作工具箱 v2 · 版面网格参考线自动生成脚本 (Adobe Illustrator ExtendScript)",
    `// 画布: ${spec.width}×${spec.height}${spec.unit} | ${spec.columns}列×${spec.rows}行 | 列槽 ${spec.columnGutter}${spec.unit} | 行槽 ${result.effectiveRowGutter}${spec.unit}`,
    "(function () {",
    '  if (app.documents.length === 0) { alert("请先在 Illustrator 中打开或新建一个文档。"); return; }',
    "  var doc = app.activeDocument;",
    "  var ab = doc.artboards[doc.artboards.getActiveArtboardIndex()];",
    "  var rect = ab.artboardRect; // [left, top, right, bottom]",
    "  var left = rect[0], top = rect[1];",
    `  var widthPt = ${wPt}, heightPt = ${hPt}, bleedPt = ${bleedPt};`,
    '  var layerName = "版面网格参考线 (Creative Toolbox)";',
    "  var layer;",
    "  try { layer = doc.layers.getByName(layerName); layer.locked = false; } catch (e) { layer = doc.layers.add(); layer.name = layerName; }",
    "  function addVGuide(xPt) {",
    "    var p = layer.pathItems.add();",
    "    p.setEntirePath([[left + xPt, top + bleedPt], [left + xPt, top - heightPt - bleedPt]]);",
    "    p.stroked = false; p.filled = false; p.guides = true;",
    "  }",
    "  function addHGuide(yPt) {",
    "    var p = layer.pathItems.add();",
    "    p.setEntirePath([[left - bleedPt, top - yPt], [left + widthPt + bleedPt, top - yPt]]);",
    "    p.stroked = false; p.filled = false; p.guides = true;",
    "  }",
    `  var vGuides = [${vPts.join(", ")}];`,
    `  var hGuides = [${hPts.join(", ")}];`,
    "  for (var i = 0; i < vGuides.length; i++) addVGuide(vGuides[i]);",
    "  for (var j = 0; j < hGuides.length; j++) addHGuide(hGuides[j]);",
    "  if (bleedPt > 0) {",
    "    var bleedBox = layer.pathItems.rectangle(top + bleedPt, left - bleedPt, widthPt + bleedPt * 2, heightPt + bleedPt * 2);",
    "    bleedBox.stroked = false; bleedBox.filled = false; bleedBox.guides = true;",
    "  }",
    "  layer.locked = true;",
    `  alert("已生成 " + (vGuides.length + hGuides.length) + " 条精确版面参考线！");`,
    "})();",
  ].join("\n");
}

/**
 * Generates a standalone vector SVG grid template ready to drag into
 * Figma, Illustrator, Sketch, Photoshop, or InDesign.
 */
export function exportGridSvg(
  spec: LayoutGridSpec,
  result: LayoutGridResult
): string {
  const b = Math.max(0, spec.bleed);
  const totalW = round2(spec.width + b * 2);
  const totalH = round2(spec.height + b * 2);
  const strokeThin = round2(Math.min(spec.width, spec.height) * 0.0022);
  const ox = b;
  const oy = b;

  const colRects = result.columns
    .map(
      (c) =>
        `    <rect x="${round2(ox + c.start)}" y="${round2(oy + result.typeArea.y)}" width="${c.size}" height="${result.typeArea.height}" fill="#007AFF" fill-opacity="0.09" stroke="#007AFF" stroke-opacity="0.45" stroke-width="${strokeThin}" />`
    )
    .join("\n");

  const rowRects = result.rows
    .map(
      (r) =>
        `    <rect x="${round2(ox + result.typeArea.x)}" y="${round2(oy + r.start)}" width="${result.typeArea.width}" height="${r.size}" fill="#34C759" fill-opacity="0.06" stroke="#34C759" stroke-opacity="0.4" stroke-width="${strokeThin}" />`
    )
    .join("\n");

  const compoundRects = result.compoundColumns
    .map(
      (c) =>
        `    <rect x="${round2(ox + c.start)}" y="${round2(oy + result.typeArea.y)}" width="${c.size}" height="${result.typeArea.height}" fill="none" stroke="#FF9500" stroke-opacity="0.7" stroke-dasharray="${round2(strokeThin * 4)} ${round2(strokeThin * 2.5)}" stroke-width="${strokeThin}" />`
    )
    .join("\n");

  const goldenLines = spec.showGoldenOverlay
    ? [
        ...result.goldenGuides.vertical.map(
          (x) =>
            `    <line x1="${round2(ox + x)}" y1="${oy}" x2="${round2(ox + x)}" y2="${round2(oy + spec.height)}" stroke="#AF52DE" stroke-width="${strokeThin}" stroke-dasharray="${round2(strokeThin * 3)} ${round2(strokeThin * 2)}" />`
        ),
        ...result.goldenGuides.horizontal.map(
          (y) =>
            `    <line x1="${ox}" y1="${round2(oy + y)}" x2="${round2(ox + spec.width)}" y2="${round2(oy + y)}" stroke="#AF52DE" stroke-width="${strokeThin}" stroke-dasharray="${round2(strokeThin * 3)} ${round2(strokeThin * 2)}" />`
        ),
      ].join("\n")
    : "";

  return [
    `<svg xmlns="http://www.w3.org/2000/svg" width="${totalW}${spec.unit}" height="${totalH}${spec.unit}" viewBox="0 0 ${totalW} ${totalH}">`,
    `  <!-- Creative Toolbox v2 Layout Grid: ${spec.width}x${spec.height}${spec.unit} (${spec.columns}x${spec.rows}) -->`,
    b > 0
      ? `  <g id="bleed"><rect x="0" y="0" width="${totalW}" height="${totalH}" fill="none" stroke="#FF3B30" stroke-width="${strokeThin}" stroke-dasharray="${round2(strokeThin * 4)} ${round2(strokeThin * 3)}" /></g>`
      : "",
    `  <g id="trim"><rect x="${ox}" y="${oy}" width="${spec.width}" height="${spec.height}" fill="#FFFFFF" stroke="#1D1D1F" stroke-width="${strokeThin}" /></g>`,
    `  <g id="margins"><rect x="${round2(ox + result.typeArea.x)}" y="${round2(oy + result.typeArea.y)}" width="${result.typeArea.width}" height="${result.typeArea.height}" fill="none" stroke="#FF2D55" stroke-width="${strokeThin}" /></g>`,
    `  <g id="columns">\n${colRects}\n  </g>`,
    `  <g id="rows">\n${rowRects}\n  </g>`,
    compoundRects ? `  <g id="compound-grid">\n${compoundRects}\n  </g>` : "",
    goldenLines ? `  <g id="golden-section">\n${goldenLines}\n  </g>` : "",
    "</svg>",
  ]
    .filter(Boolean)
    .join("\n");
}

export function exportCssGridSnippet(
  spec: LayoutGridSpec,
  result: LayoutGridResult
): string {
  const u = spec.unit;
  const m = result.effectiveMargins;
  return [
    `/* 创作工具箱 v2 · 版面网格 CSS (${spec.width}×${spec.height}${u}, ${spec.columns}列×${spec.rows}行) */`,
    ".layout-grid {",
    `  width: ${spec.width}${u};`,
    `  min-height: ${spec.height}${u};`,
    `  padding: ${m.top}${u} ${m.right}${u} ${m.bottom}${u} ${m.left}${u};`,
    "  box-sizing: border-box;",
    "  display: grid;",
    `  grid-template-columns: repeat(${spec.columns}, minmax(0, 1fr));`,
    `  grid-template-rows: repeat(${spec.rows}, ${result.rowHeight}${u});`,
    `  column-gap: ${spec.columnGutter}${u};`,
    `  row-gap: ${result.effectiveRowGutter}${u};`,
    "}",
  ].join("\n");
}

export function exportGuidesCoordinateSheet(
  spec: LayoutGridSpec,
  result: LayoutGridResult
): string {
  const u = spec.unit;
  const m = result.effectiveMargins;
  const lines = [
    `# 版面网格系统规格书（${spec.width}×${spec.height}${u}）`,
    "",
    `- 画布比例：${result.aspectRatioLabel} · 分辨率：${spec.dpi} DPI · 出血：${spec.bleed}${u}`,
    `- 页边距（天头/地脚/订口左/切口右）：${m.top}${u} / ${m.bottom}${u} / ${m.left}${u} / ${m.right}${u}`,
    `- 版心尺寸（Type Area）：${result.typeArea.width} × ${result.typeArea.height}${u}（占版面 ${result.typeArea.areaPercent}%）`,
    `- 网格切分：${spec.columns} 列 × ${spec.rows} 行 · 单栏宽 ${result.columnWidth}${u} · 列槽 ${spec.columnGutter}${u} · 单行高 ${result.rowHeight}${u} · 行槽 ${result.effectiveRowGutter}${u}`,
  ];
  if (result.baseline.enabled) {
    lines.push(
      `- 瑞士基线对齐：步进 ${result.baseline.step}${u} · 总行数 ${result.baseline.totalLines} 行 · 每模块 ${result.baseline.linesPerRow} 行 + 行槽 ${result.baseline.gutterLines} 行（地脚自动微调 +${result.baseline.bottomAdjustment}${u}）`
    );
  }
  lines.push(
    "",
    `## 垂直参考线 X 坐标 (${u})`,
    result.verticalGuides.map((v) => `${v}${u}`).join(" · "),
    "",
    `## 水平参考线 Y 坐标 (${u})`,
    result.horizontalGuides.map((v) => `${v}${u}`).join(" · "),
    "",
    "## 跨栏模块宽度速查",
    ...result.columnSpans.map(
      (s) =>
        `- ${s.span} 栏：${s.width}${u}（约 ${s.widthPx}px · 汉字约 ${s.estimatedCjkChars} 字/行）`
    )
  );
  return lines.join("\n");
}
