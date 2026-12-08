import assert from "node:assert/strict";
import test from "node:test";
import {
  buildSpecFromPreset,
  computeMarginCanon,
  exportCssGridSnippet,
  exportGridSvg,
  exportGuidesCoordinateSheet,
  exportIllustratorJsx,
  GRID_CANVAS_PRESETS,
  solveLayoutGrid,
} from "../apps/desktop/src/lib/layoutGrid.ts";

test("Van de Graaf ninths canon produces exact 2:3:4:6 proportion on 2:3 page", () => {
  // 180 x 270 mm (exact 2:3 page) -> inner=20, top=30, outer=40, bottom=60 (2:3:4:6!)
  const m = computeMarginCanon(180, 270, "van_de_graaf_9");
  assert.equal(m.left, 20);
  assert.equal(m.top, 30);
  assert.equal(m.right, 40);
  assert.equal(m.bottom, 60);

  const res = solveLayoutGrid({
    width: 180,
    height: 270,
    unit: "mm",
    dpi: 300,
    bleed: 3,
    marginTop: m.top,
    marginBottom: m.bottom,
    marginLeft: m.left,
    marginRight: m.right,
    columns: 3,
    rows: 4,
    columnGutter: 4,
    rowGutter: 4,
    compoundColumns: 0,
    baselineEnabled: false,
    baselineStep: 4,
    rowGutterLines: 1,
    bodyFontSize: 10,
    showGoldenOverlay: false,
    showThirdsOverlay: false,
  });
  assert.equal(res.valid, true);
  // Classic Van de Graaf property: Type Area height == Page Width (180mm)!
  assert.equal(res.typeArea.width, 120);
  assert.equal(res.typeArea.height, 180);
  assert.match(res.aspectRatioLabel, /2:3/);
});

test("Josef Müller-Brockmann baseline snap locks rows + gutters to exact integer multiples of leading", () => {
  // 516pt example: 4 rows * 10 lines + 3 gutters * 1 line = 43 lines * 12pt = 516pt
  const res = solveLayoutGrid({
    width: 595,
    height: 620,
    unit: "pt",
    dpi: 72,
    bleed: 0,
    marginTop: 48,
    marginBottom: 50, // raw type height = 522pt -> snaps to 516pt, bottom gets +6pt
    marginLeft: 48,
    marginRight: 48,
    columns: 4,
    rows: 4,
    columnGutter: 12,
    rowGutter: 12,
    compoundColumns: 0,
    baselineEnabled: true,
    baselineStep: 12,
    rowGutterLines: 1,
    bodyFontSize: 10,
    showGoldenOverlay: false,
    showThirdsOverlay: false,
  });
  assert.equal(res.valid, true);
  assert.equal(res.baseline.linesPerRow, 10);
  assert.equal(res.baseline.totalLines, 43);
  assert.equal(res.baseline.snappedTypeHeight, 516);
  assert.equal(res.baseline.bottomAdjustment, 6);
  assert.equal(res.effectiveMargins.bottom, 56);
  assert.equal(res.rowHeight, 120);
  assert.equal(res.effectiveRowGutter, 12);
});

test("Karl Gerstner 58-unit compound grid divides 58 units cleanly across 2/3/4/5/6 columns", () => {
  const a4 = GRID_CANVAS_PRESETS.find((p) => p.id === "print-a4");
  assert.ok(a4);
  const spec = buildSpecFromPreset(a4);
  const res = solveLayoutGrid({ ...spec, compoundColumns: 4 });
  assert.equal(res.valid, true);
  assert.equal(res.compoundColumns.length, 4);
  assert.equal(res.gerstner58.layouts.length, 5);
  for (const row of res.gerstner58.layouts) {
    assert.equal(row.columns * row.colUnits + (row.columns - 1) * row.gutterUnits, 58);
  }
});

test("exporters produce valid Illustrator JSX, SVG, CSS Grid, and coordinate sheets", () => {
  const web = GRID_CANVAS_PRESETS.find((p) => p.id === "ui-web-1440");
  assert.ok(web);
  const spec = { ...buildSpecFromPreset(web), showGoldenOverlay: true };
  const res = solveLayoutGrid(spec);

  const jsx = exportIllustratorJsx(spec, res);
  assert.match(jsx, /doc\.artboards/);
  assert.match(jsx, /p\.guides = true/);

  const svg = exportGridSvg(spec, res);
  assert.match(svg, /^<svg xmlns="http:\/\/www\.w3\.org\/2000\/svg"/);
  assert.match(svg, /id="columns"/);
  assert.match(svg, /id="golden-section"/);

  const css = exportCssGridSnippet(spec, res);
  assert.match(css, /grid-template-columns: repeat\(12, minmax\(0, 1fr\)\)/);

  const sheet = exportGuidesCoordinateSheet(spec, res);
  assert.match(sheet, /垂直参考线 X 坐标/);
  assert.match(sheet, /跨栏模块宽度速查/);
});
