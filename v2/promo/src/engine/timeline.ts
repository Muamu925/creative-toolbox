export type AspectMode = "16:9" | "9:16";

export interface SceneDefinition {
  id: string;
  index: number;
  title: string;
  shortLabel: string;
  start: number;
  end: number;
  surface: "dark" | "light";
}

export const TOTAL_DURATION = 45.0;

export const SCENES: SceneDefinition[] = [
  {
    id: "chaos",
    index: 1,
    title: "痛点混沌 · 一念归一",
    shortLabel: "01 开场",
    start: 0.0,
    end: 6.2,
    surface: "dark",
  },
  {
    id: "workbench",
    index: 2,
    title: "液态玻璃工作台亮相",
    shortLabel: "02 工作台",
    start: 6.2,
    end: 13.0,
    surface: "light",
  },
  {
    id: "design-magic",
    index: 3,
    title: "防崩 · 转曲还原 · 安全清理",
    shortLabel: "03 高光",
    start: 13.0,
    end: 24.5,
    surface: "light",
  },
  {
    id: "ai-batch",
    index: 4,
    title: "桌面常驻 AI & 离线批处理",
    shortLabel: "04 AI 效率",
    start: 24.5,
    end: 31.5,
    surface: "light",
  },
  {
    id: "open-source",
    index: 5,
    title: "5 分钟插件生态 · 开源共创",
    shortLabel: "05 共创",
    start: 31.5,
    end: 39.2,
    surface: "dark",
  },
  {
    id: "finale",
    index: 6,
    title: "品牌定格 CTA",
    shortLabel: "06 收尾",
    start: 39.2,
    end: 45.0,
    surface: "light",
  },
];

export function clamp01(v: number): number {
  if (v <= 0) return 0;
  if (v >= 1) return 1;
  return v;
}

export function prog(t: number, start: number, end: number): number {
  if (end <= start) return t >= end ? 1 : 0;
  return clamp01((t - start) / (end - start));
}

export function lerp(a: number, b: number, p: number): number {
  return a + (b - a) * p;
}

export function easeOutCubic(p: number): number {
  const x = clamp01(p);
  return 1 - Math.pow(1 - x, 3);
}

export function easeOutExpo(p: number): number {
  const x = clamp01(p);
  return x === 1 ? 1 : 1 - Math.pow(2, -10 * x);
}

export function easeInOutCubic(p: number): number {
  const x = clamp01(p);
  return x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2;
}

export function easeOutBack(p: number, overshoot = 1.55): number {
  const x = clamp01(p);
  const c3 = overshoot + 1;
  return 1 + c3 * Math.pow(x - 1, 3) + overshoot * Math.pow(x - 1, 2);
}

export function springOut(p: number): number {
  const x = clamp01(p);
  if (x === 0 || x === 1) return x;
  return 1 - Math.exp(-7.2 * x) * Math.cos(10.5 * x);
}

/**
 * Smooth envelope returning 0 outside [start - padIn, end + padOut] and 1 inside.
 */
export function sceneEnvelope(
  t: number,
  start: number,
  end: number,
  fadeIn = 0.45,
  fadeOut = 0.45
): number {
  if (t < start - 0.05 || t > end + fadeOut) return 0;
  const inP = start === 0 ? 1 : easeOutCubic(prog(t, start, start + fadeIn));
  const outP =
    end >= TOTAL_DURATION
      ? 1
      : 1 - easeInOutCubic(prog(t, end - fadeOut * 0.4, end + fadeOut * 0.6));
  return clamp01(inP * outP);
}

export function activeSceneAt(t: number): SceneDefinition {
  for (let i = SCENES.length - 1; i >= 0; i--) {
    if (t >= SCENES[i].start) return SCENES[i];
  }
  return SCENES[0];
}

export function formatTimecode(seconds: number): string {
  const clamped = Math.max(0, Math.min(TOTAL_DURATION, seconds));
  const mins = Math.floor(clamped / 60);
  const secs = Math.floor(clamped % 60);
  const hundredths = Math.floor((clamped - Math.floor(clamped)) * 100);
  return `${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}.${String(
    hundredths
  ).padStart(2, "0")}`;
}
