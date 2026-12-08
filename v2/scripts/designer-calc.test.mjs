import assert from "node:assert/strict";
import test from "node:test";
import {
  evaluateDesignerCalc,
  wcagContrastRatio,
} from "../apps/desktop/src/lib/designerCalc.ts";

test("A4 print preset calculates 300 DPI net and +3mm bleed dimensions", () => {
  const res = evaluateDesignerCalc("A4 @300");
  assert.equal(res.length, 2);
  assert.equal(res[0].copyValue, "2480x3508");
  assert.equal(res[1].copyValue, "2551x3579");
});

test("physical mm dimensions convert accurately to pixels", () => {
  const res = evaluateDesignerCalc("210x297mm @300");
  assert.equal(res[0].copyValue, "2480x3508");
  const px2mm = evaluateDesignerCalc("2480x3508px @300");
  assert.match(px2mm[0].copyValue, /^210\.0×297\.0mm$/);
});

test("HEX color converts to CMYK/RGB/HSL and computes WCAG contrast", () => {
  const res = evaluateDesignerCalc("#007AFF");
  assert.equal(res.length, 2);
  assert.equal(res[0].copyValue, "CMYK(100, 52, 0, 0)");
  assert.equal(res[1].copyValue, "rgb(0, 122, 255)");

  const wcag = evaluateDesignerCalc("#000000 #FFFFFF");
  assert.equal(wcag.length, 1);
  assert.equal(wcag[0].badge, "AAA 极佳");
  assert.ok(wcagContrastRatio("#000000", "#FFFFFF") > 20.9);
});

test("aspect ratio and CSS px/rem conversions work cleanly", () => {
  const ratio = evaluateDesignerCalc("3:4 1200");
  assert.equal(ratio.length, 2);
  assert.equal(ratio[0].copyValue, "1200x1600");
  assert.equal(ratio[1].copyValue, "900x1200");

  const rem = evaluateDesignerCalc("24px rem");
  assert.equal(rem[0].copyValue, "1.5rem");

  const px = evaluateDesignerCalc("1.5rem");
  assert.equal(px[0].copyValue, "24px");

  const grid = evaluateDesignerCalc("grid 1440 12 24 80");
  assert.equal(grid.length, 1);
  assert.equal(grid[0].category, "版面网格");
  assert.equal(grid[0].copyValue, "84.67px");

  const cnGrid = evaluateDesignerCalc("网格 210mm 6 4 15");
  assert.equal(cnGrid.length, 1);
  assert.equal(cnGrid[0].copyValue, "26.67mm");
});
