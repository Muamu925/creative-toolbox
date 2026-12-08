export interface DesignerCalcResult {
  id: string;
  category: "印刷尺寸" | "色彩转换" | "对比度" | "画幅比例" | "单位换算" | "版面网格";
  title: string;
  subtitle: string;
  copyValue: string;
  swatchHex?: string;
  secondarySwatchHex?: string;
  badge?: string;
}

interface PaperPreset {
  name: string;
  aliases: string[];
  widthMm: number;
  heightMm: number;
}

const PAPER_PRESETS: PaperPreset[] = [
  { name: "A0", aliases: ["a0"], widthMm: 841, heightMm: 1189 },
  { name: "A1", aliases: ["a1"], widthMm: 594, heightMm: 841 },
  { name: "A2 海报", aliases: ["a2"], widthMm: 420, heightMm: 594 },
  { name: "A3", aliases: ["a3"], widthMm: 297, heightMm: 420 },
  { name: "A4", aliases: ["a4"], widthMm: 210, heightMm: 297 },
  { name: "A5", aliases: ["a5"], widthMm: 148, heightMm: 210 },
  { name: "A6 明信片", aliases: ["a6"], widthMm: 105, heightMm: 148 },
  { name: "B4", aliases: ["b4"], widthMm: 250, heightMm: 353 },
  { name: "B5", aliases: ["b5"], widthMm: 176, heightMm: 250 },
  { name: "标准名片", aliases: ["名片", "card"], widthMm: 90, heightMm: 54 },
];

const MM_PER_INCH = 25.4;

function mmToPx(mm: number, dpi: number): number {
  return Math.round((mm / MM_PER_INCH) * dpi);
}

function pxToMm(px: number, dpi: number): number {
  return (px / dpi) * MM_PER_INCH;
}

function normalizeHex(raw: string): string | null {
  const cleaned = raw.trim().replace(/^#/, "");
  if (/^[0-9a-fA-F]{3}$/.test(cleaned)) {
    return (
      "#" +
      cleaned
        .split("")
        .map((c) => c + c)
        .join("")
        .toUpperCase()
    );
  }
  if (/^[0-9a-fA-F]{6}$/.test(cleaned)) {
    return "#" + cleaned.toUpperCase();
  }
  return null;
}

function hexToRgb(hex: string): [number, number, number] {
  const n = parseInt(hex.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function rgbToCmyk(r: number, g: number, b: number): [number, number, number, number] {
  const rf = r / 255;
  const gf = g / 255;
  const bf = b / 255;
  const k = 1 - Math.max(rf, gf, bf);
  if (k >= 0.9999) {
    return [0, 0, 0, 100];
  }
  const c = ((1 - rf - k) / (1 - k)) * 100;
  const m = ((1 - gf - k) / (1 - k)) * 100;
  const y = ((1 - bf - k) / (1 - k)) * 100;
  return [Math.round(c), Math.round(m), Math.round(y), Math.round(k * 100)];
}

function rgbToHsl(r: number, g: number, b: number): [number, number, number] {
  const rf = r / 255;
  const gf = g / 255;
  const bf = b / 255;
  const max = Math.max(rf, gf, bf);
  const min = Math.min(rf, gf, bf);
  const l = (max + min) / 2;
  if (max === min) {
    return [0, 0, Math.round(l * 100)];
  }
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h = 0;
  if (max === rf) h = (gf - bf) / d + (gf < bf ? 6 : 0);
  else if (max === gf) h = (bf - rf) / d + 2;
  else h = (rf - gf) / d + 4;
  return [Math.round((h / 6) * 360), Math.round(s * 100), Math.round(l * 100)];
}

function relativeLuminance(r: number, g: number, b: number): number {
  const toLinear = (c: number) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  };
  return 0.2126 * toLinear(r) + 0.7152 * toLinear(g) + 0.0722 * toLinear(b);
}

export function wcagContrastRatio(hexA: string, hexB: string): number {
  const [r1, g1, b1] = hexToRgb(hexA);
  const [r2, g2, b2] = hexToRgb(hexB);
  const l1 = relativeLuminance(r1, g1, b1);
  const l2 = relativeLuminance(r2, g2, b2);
  const lighter = Math.max(l1, l2);
  const darker = Math.min(l1, l2);
  return (lighter + 0.05) / (darker + 0.05);
}

function wcagBadge(ratio: number): string {
  if (ratio >= 7) return "AAA 极佳";
  if (ratio >= 4.5) return "AA 通过";
  if (ratio >= 3) return "AA 大字";
  return "不达标";
}

function formatPrintResults(
  label: string,
  widthMm: number,
  heightMm: number,
  dpi: number
): DesignerCalcResult[] {
  const wPx = mmToPx(widthMm, dpi);
  const hPx = mmToPx(heightMm, dpi);
  const bleedW = mmToPx(widthMm + 6, dpi);
  const bleedH = mmToPx(heightMm + 6, dpi);
  return [
    {
      id: `calc-print-${label}-${dpi}`,
      category: "印刷尺寸",
      title: `${label} (${widthMm}×${heightMm}mm @ ${dpi} DPI) → ${wPx} × ${hPx} px`,
      subtitle: `含四边 3mm 出血 (${widthMm + 6}×${heightMm + 6}mm)：${bleedW} × ${bleedH} px · 回车复制净尺寸`,
      copyValue: `${wPx}x${hPx}`,
      badge: `${dpi} DPI`,
    },
    {
      id: `calc-print-bleed-${label}-${dpi}`,
      category: "印刷尺寸",
      title: `${label} 含 3mm 出血画布：${bleedW} × ${bleedH} px`,
      subtitle: `净尺寸 ${widthMm}×${heightMm}mm + 双边 6mm 出血 @ ${dpi} DPI · 回车复制出血尺寸`,
      copyValue: `${bleedW}x${bleedH}`,
      badge: "+3mm 出血",
    },
  ];
}

export function evaluateDesignerCalc(rawQuery: string): DesignerCalcResult[] {
  const q = rawQuery.trim();
  if (q.length < 2) return [];

  const results: DesignerCalcResult[] = [];

  // 0. Quick layout grid column subdivision: `grid 1440 12 24 80` or `网格 210 6 4 18`
  const gridMatch = q.match(
    /^(?:grid|网格)\s+(\d+(?:\.\d+)?)\s*(mm|px|pt)?\s+(\d{1,2})\s*(?:栏|列|c)?(?:\s+(\d+(?:\.\d+)?))?(?:\s+(\d+(?:\.\d+)?))?$/i
  );
  if (gridMatch) {
    const totalWidth = Number(gridMatch[1]);
    const unit = (gridMatch[2]?.toLowerCase() || (totalWidth <= 450 ? "mm" : "px")) as
      | "mm"
      | "px"
      | "pt";
    const cols = Math.max(1, Math.min(24, Number(gridMatch[3])));
    const gutter = gridMatch[4] !== undefined ? Number(gridMatch[4]) : unit === "mm" ? 4 : 24;
    const margin = gridMatch[5] !== undefined ? Number(gridMatch[5]) : unit === "mm" ? 15 : 64;
    const typeW = totalWidth - margin * 2;
    const colW = (typeW - (cols - 1) * gutter) / cols;
    if (typeW > 0 && colW > 0) {
      const colRounded = Math.round(colW * 100) / 100;
      const twoCol = Math.round((colW * 2 + gutter) * 100) / 100;
      const threeCol = Math.round((colW * 3 + gutter * 2) * 100) / 100;
      return [
        {
          id: `calc-grid-${totalWidth}-${cols}-${gutter}-${margin}`,
          category: "版面网格",
          title: `${totalWidth}${unit} · ${cols} 栏 → 单栏宽 ${colRounded}${unit}`,
          subtitle: `版心 ${Math.round(typeW * 100) / 100}${unit}（左右边距各 ${margin}${unit} · 栏槽 ${gutter}${unit}）· 2栏 ${twoCol}${unit}${cols >= 3 ? ` · 3栏 ${threeCol}${unit}` : ""}`,
          copyValue: `${colRounded}${unit}`,
          badge: `${cols} 栏网格`,
        },
      ];
    }
  }

  // 1. Two-color WCAG contrast check: `#007AFF #FFFFFF` or `#007AFF vs #FFF`
  const twoHexMatch = q.match(
    /^(#[0-9a-fA-F]{3,6})\s*(?:vs|\/|,|\s+)\s*(#[0-9a-fA-F]{3,6})$/i
  );
  if (twoHexMatch) {
    const hexA = normalizeHex(twoHexMatch[1]);
    const hexB = normalizeHex(twoHexMatch[2]);
    if (hexA && hexB) {
      const ratio = wcagContrastRatio(hexA, hexB);
      const rounded = ratio.toFixed(2);
      const badge = wcagBadge(ratio);
      results.push({
        id: `calc-wcag-${hexA}-${hexB}`,
        category: "对比度",
        title: `WCAG 2.1 对比度 ${rounded} : 1`,
        subtitle: `${hexA} 对比 ${hexB} · 正文 AA(4.5) ${ratio >= 4.5 ? "✓" : "✗"} · 大字 AA(3.0) ${ratio >= 3 ? "✓" : "✗"} · AAA(7.0) ${ratio >= 7 ? "✓" : "✗"}`,
        copyValue: `${rounded}:1 (${badge})`,
        swatchHex: hexA,
        secondarySwatchHex: hexB,
        badge,
      });
      return results;
    }
  }

  // 2. Single HEX color conversion: `#007AFF` or `#f60`
  const singleHexMatch = q.match(/^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/);
  if (singleHexMatch) {
    const hex = normalizeHex(q);
    if (hex) {
      const [r, g, b] = hexToRgb(hex);
      const [c, m, y, k] = rgbToCmyk(r, g, b);
      const [h, s, l] = rgbToHsl(r, g, b);
      const onWhite = wcagContrastRatio(hex, "#FFFFFF");
      const onBlack = wcagContrastRatio(hex, "#000000");
      const recommendedText = onWhite >= onBlack ? "白字更清晰" : "黑字更清晰";
      results.push(
        {
          id: `calc-color-cmyk-${hex}`,
          category: "色彩转换",
          title: `CMYK(${c}, ${m}, ${y}, ${k})`,
          subtitle: `${hex} · RGB(${r}, ${g}, ${b}) · HSL(${h}°, ${s}%, ${l}%) · 回车复制 CMYK`,
          copyValue: `CMYK(${c}, ${m}, ${y}, ${k})`,
          swatchHex: hex,
          badge: "印刷四色",
        },
        {
          id: `calc-color-rgb-${hex}`,
          category: "色彩转换",
          title: `rgb(${r}, ${g}, ${b}) · hsl(${h}, ${s}%, ${l}%)`,
          subtitle: `配白字 ${onWhite.toFixed(2)}:1 (${wcagBadge(onWhite)}) · 配黑字 ${onBlack.toFixed(2)}:1 (${wcagBadge(onBlack)}) · ${recommendedText}`,
          copyValue: `rgb(${r}, ${g}, ${b})`,
          swatchHex: hex,
          badge: recommendedText,
        }
      );
      return results;
    }
  }

  // 3. Paper preset print size: `A4`, `A4 @300`, `A3 150dpi`, `名片`
  const lower = q.toLowerCase();
  const dpiMatch = lower.match(/(?:@|\s)(\d{2,4})\s*(?:dpi|ppi)?$/i);
  const explicitDpi = dpiMatch ? Number(dpiMatch[1]) : null;
  const presetToken = dpiMatch
    ? lower.slice(0, dpiMatch.index).trim()
    : lower;
  const preset = PAPER_PRESETS.find((p) => p.aliases.includes(presetToken));
  if (preset) {
    const dpi = explicitDpi && explicitDpi >= 36 && explicitDpi <= 2400 ? explicitDpi : 300;
    return formatPrintResults(preset.name, preset.widthMm, preset.heightMm, dpi);
  }

  // 4. Physical WxH to pixels: `210x297mm`, `210*297mm @300`, `10x15cm @300`, `8.5x11in @300`
  const physRect = q.match(
    /^(\d+(?:\.\d+)?)\s*[x×*]\s*(\d+(?:\.\d+)?)\s*(mm|cm|in|inch)\s*(?:@?\s*(\d{2,4})\s*(?:dpi|ppi)?)?$/i
  );
  if (physRect) {
    const wVal = Number(physRect[1]);
    const hVal = Number(physRect[2]);
    const unit = physRect[3].toLowerCase();
    const dpi = physRect[4] ? Number(physRect[4]) : 300;
    if (wVal > 0 && hVal > 0 && dpi >= 36 && dpi <= 2400) {
      const factor = unit === "cm" ? 10 : unit.startsWith("in") ? MM_PER_INCH : 1;
      const wMm = Number((wVal * factor).toFixed(1));
      const hMm = Number((hVal * factor).toFixed(1));
      return formatPrintResults(`${wVal}×${hVal}${unit}`, wMm, hMm, dpi);
    }
  }

  // 5. Pixel WxH to mm/cm: `1920x1080px @300` or `2480x3508 @300`
  const pxRect = q.match(
    /^(\d+(?:\.\d+)?)\s*[x×*]\s*(\d+(?:\.\d+)?)\s*(?:px)?\s*@\s*(\d{2,4})\s*(?:dpi|ppi)?$/i
  );
  if (pxRect) {
    const wPx = Number(pxRect[1]);
    const hPx = Number(pxRect[2]);
    const dpi = Number(pxRect[3]);
    if (wPx > 0 && hPx > 0 && dpi >= 36 && dpi <= 2400) {
      const wMm = pxToMm(wPx, dpi);
      const hMm = pxToMm(hPx, dpi);
      return [
        {
          id: `calc-px2mm-${wPx}x${hPx}-${dpi}`,
          category: "印刷尺寸",
          title: `${wPx} × ${hPx} px @ ${dpi} DPI → ${wMm.toFixed(1)} × ${hMm.toFixed(1)} mm`,
          subtitle: `合 ${(wMm / 10).toFixed(2)} × ${(hMm / 10).toFixed(2)} cm · 回车复制物理尺寸`,
          copyValue: `${wMm.toFixed(1)}×${hMm.toFixed(1)}mm`,
          badge: `${dpi} DPI`,
        },
      ];
    }
  }

  // 6. Single physical dimension to px: `210mm`, `210mm @300`, `15cm @300`
  const singlePhys = q.match(
    /^(\d+(?:\.\d+)?)\s*(mm|cm|in|inch)\s*(?:@?\s*(\d{2,4})\s*(?:dpi|ppi)?)?$/i
  );
  if (singlePhys) {
    const val = Number(singlePhys[1]);
    const unit = singlePhys[2].toLowerCase();
    const dpi = singlePhys[3] ? Number(singlePhys[3]) : 300;
    if (val > 0 && dpi >= 36 && dpi <= 2400) {
      const mm = unit === "cm" ? val * 10 : unit.startsWith("in") ? val * MM_PER_INCH : val;
      const px300 = mmToPx(mm, dpi);
      const px72 = mmToPx(mm, 72);
      return [
        {
          id: `calc-len-${val}${unit}-${dpi}`,
          category: "单位换算",
          title: `${val}${unit} @ ${dpi} DPI → ${px300} px`,
          subtitle: `72 DPI 屏幕参考：${px72} px · 回车复制 ${px300}px`,
          copyValue: `${px300}px`,
          badge: `${dpi} DPI`,
        },
      ];
    }
  }

  // 7. Aspect ratio solver: `3:4 1200`, `16:9 1920`, `4:3 1600`
  const ratioMatch = q.match(/^(\d+(?:\.\d+)?)\s*[:：/]\s*(\d+(?:\.\d+)?)\s+(\d+(?:\.\d+)?)\s*(?:px)?$/i);
  if (ratioMatch) {
    const rw = Number(ratioMatch[1]);
    const rh = Number(ratioMatch[2]);
    const edge = Number(ratioMatch[3]);
    if (rw > 0 && rh > 0 && edge > 0) {
      const hForW = Math.round((edge * rh) / rw);
      const wForH = Math.round((edge * rw) / rh);
      return [
        {
          id: `calc-ratio-w-${rw}-${rh}-${edge}`,
          category: "画幅比例",
          title: `按宽 ${edge} px（${rw}:${rh}）→ ${edge} × ${hForW} px`,
          subtitle: `若按高 ${edge} px 则为 ${wForH} × ${edge} px · 回车复制宽基准尺寸`,
          copyValue: `${edge}x${hForW}`,
          badge: `${rw}:${rh}`,
        },
        {
          id: `calc-ratio-h-${rw}-${rh}-${edge}`,
          category: "画幅比例",
          title: `按高 ${edge} px（${rw}:${rh}）→ ${wForH} × ${edge} px`,
          subtitle: `等比换算（${rw}:${rh}）· 回车复制高基准尺寸`,
          copyValue: `${wForH}x${edge}`,
          badge: `${rw}:${rh}`,
        },
      ];
    }
  }

  // 8. CSS px <-> rem conversion: `24px rem`, `24px`, `1.5rem`, `1.5rem px`
  const pxToRemMatch = q.match(/^(\d+(?:\.\d+)?)\s*px(?:\s+(?:to\s+)?rem)?$/i);
  if (pxToRemMatch) {
    const px = Number(pxToRemMatch[1]);
    if (px > 0) {
      const rem = Number((px / 16).toFixed(4));
      return [
        {
          id: `calc-px-rem-${px}`,
          category: "单位换算",
          title: `${px}px → ${rem}rem`,
          subtitle: `16px 基准 · 300 DPI 印刷约 ${pxToMm(px, 300).toFixed(2)} mm · 回车复制 ${rem}rem`,
          copyValue: `${rem}rem`,
          badge: "CSS",
        },
      ];
    }
  }

  const remToPxMatch = q.match(/^(\d+(?:\.\d+)?)\s*rem(?:\s+(?:to\s+)?px)?$/i);
  if (remToPxMatch) {
    const rem = Number(remToPxMatch[1]);
    if (rem > 0) {
      const px = Number((rem * 16).toFixed(2));
      return [
        {
          id: `calc-rem-px-${rem}`,
          category: "单位换算",
          title: `${rem}rem → ${px}px`,
          subtitle: `基于根字号 16px 换算 · 回车复制 ${px}px`,
          copyValue: `${px}px`,
          badge: "CSS",
        },
      ];
    }
  }

  return results;
}
