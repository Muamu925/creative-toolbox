import {
  Blocks,
  Code2,
  Film,
  GitPullRequest,
  ImageDown,
  Layers,
  Minimize2,
  Plus,
  Spline,
  Terminal,
} from "lucide-react";
import {
  type AspectMode,
  easeOutBack,
  easeOutCubic,
  prog,
  sceneEnvelope,
  springOut,
} from "../engine/timeline";

interface SceneProps {
  t: number;
  aspect: AspectMode;
}

const CLI_CMD = "node scripts/create-ct-plugin.mjs --id brand-export";

const ECOSYSTEM_CARDS = [
  {
    title: "批量转 WebP",
    desc: "本地多线程 · 透明通道无损",
    tag: "Image",
    accent: "#38bdf8",
    Icon: ImageDown,
  },
  {
    title: "VTracer 矢量化",
    desc: "位图极速拟合纯净 SVG 路径",
    tag: "Vector",
    accent: "#fb923c",
    Icon: Spline,
  },
  {
    title: "FFmpeg 动图工坊",
    desc: "录屏直出高清 GIF / WebM",
    tag: "Media",
    accent: "#a78bfa",
    Icon: Film,
  },
  {
    title: "Oxipng 无损瘦身",
    desc: "极限压榨切图体积零画质损失",
    tag: "Optimize",
    accent: "#34d399",
    Icon: Minimize2,
  },
  {
    title: "Illustrator 画板整理",
    desc: "批量规范命名与印前一键导出",
    tag: "Design",
    accent: "#f472b6",
    Icon: Layers,
  },
];

export function SceneOpenSource({ t, aspect }: SceneProps) {
  const env = sceneEnvelope(t, 31.5, 39.2, 0.45, 0.5);
  if (env <= 0.001) return null;

  const isPortrait = aspect === "9:16";

  const headerP = easeOutCubic(prog(t, 31.65, 32.35));
  const terminalP = springOut(prog(t, 31.95, 32.7));

  // Deterministic terminal typing matching soundEngine type_tick cues (32.3s - 34.05s)
  const typeP = prog(t, 32.25, 34.12);
  const typedCmd = CLI_CMD.slice(0, Math.floor(typeP * CLI_CMD.length));
  const outLine1P = easeOutCubic(prog(t, 34.18, 34.55));
  const outLine2P = easeOutCubic(prog(t, 34.48, 34.85));

  const trustP = easeOutCubic(prog(t, 36.4, 37.2));

  return (
    <div
      className="dev-dot-grid absolute inset-0 overflow-hidden bg-[#070b15] text-white"
      style={{ opacity: env }}
    >
      {/* Ambient Cobalt & Indigo Aurora Glow */}
      <div
        className="pointer-events-none absolute -top-24 left-1/2 h-[540px] w-[1120px] -translate-x-1/2 rounded-full blur-[120px]"
        style={{
          background:
            "radial-gradient(circle, rgba(0,122,255,0.28) 0%, rgba(88,86,214,0.16) 48%, transparent 74%)",
        }}
      />

      <div
        className={`relative z-10 flex h-full w-full flex-col items-center justify-center ${
          isPortrait ? "px-10 py-14" : "px-16 py-10"
        }`}
      >
        {/* Header */}
        <div
          className={`flex flex-col items-center text-center ${
            isPortrait ? "mb-9" : "mb-8"
          }`}
          style={{
            opacity: headerP,
            transform: `translate3d(0, ${(1 - headerP) * 26}px, 0)`,
          }}
        >
          <span className="inline-flex items-center gap-2 rounded-full border border-[#38bdf8]/30 bg-[#007aff]/15 px-5 py-1.5 font-mono text-[15px] font-semibold tracking-wider text-[#7dd3fc]">
            <Blocks className="h-4 w-4" />
            OPEN PLUGIN ECOSYSTEM · MIT LICENSE
          </span>
          <h2
            className={`mt-4 font-semibold tracking-[-0.03em] text-white ${
              isPortrait ? "text-[56px] leading-[1.12]" : "text-[60px] leading-[1.08]"
            }`}
          >
            5 分钟写一个插件 ·{" "}
            <span className="bg-gradient-to-r from-[#60a5fa] via-[#38bdf8] to-[#a78bfa] bg-clip-text text-transparent">
              欢迎设计师与开发者共创
            </span>
          </h2>
        </div>

        {/* Dark Glass Terminal Card */}
        <div
          className="lg-dark-glass w-full overflow-hidden rounded-[26px]"
          style={{
            maxWidth: isPortrait ? 940 : 1280,
            opacity: Math.min(1, terminalP * 1.3),
            transform: `translate3d(0, ${(1 - terminalP) * 30}px, 0) scale(${
              0.96 + terminalP * 0.04
            })`,
          }}
        >
          <div className="flex items-center justify-between border-b border-white/[0.08] bg-white/[0.03] px-6 py-3.5">
            <div className="flex items-center gap-2">
              <span className="h-3 w-3 rounded-full bg-[#ff5f57]" />
              <span className="h-3 w-3 rounded-full bg-[#febc2e]" />
              <span className="h-3 w-3 rounded-full bg-[#28c840]" />
            </div>
            <span className="inline-flex items-center gap-2 font-mono text-[14px] text-white/55">
              <Terminal className="h-4 w-4 text-[#38bdf8]" />
              creative-toolbox/v2 — ct-plugin-cli
            </span>
            <span className="font-mono text-[13px] text-[#34d399]">
              schema v1
            </span>
          </div>

          <div className="px-7 py-5 font-mono text-[19px] leading-[1.75]">
            <div className="flex items-center gap-2.5 text-white">
              <span className="text-[#38bdf8]">$</span>
              <span>{typedCmd}</span>
              {typeP < 0.99 && (
                <span
                  className="inline-block h-[22px] w-[10px] bg-[#38bdf8]"
                  style={{ opacity: Math.sin(t * 16) > 0 ? 1 : 0.15 }}
                />
              )}
            </div>

            <div
              className="mt-1.5 text-[17px] text-[#34d399]"
              style={{
                opacity: outLine1P,
                transform: `translate3d(0, ${(1 - outLine1P) * 8}px, 0)`,
              }}
            >
              ✓ Generated ct-plugin.json + React UI / Rust 离线桥接模板 (0.4s)
            </div>
            <div
              className="text-[17px] text-[#93c5fd]"
              style={{
                opacity: outLine2P,
                transform: `translate3d(0, ${(1 - outLine2P) * 8}px, 0)`,
              }}
            >
              ✓ Ready for hot preview &amp; community PR → Muamu925/creative-toolbox
            </div>
          </div>
        </div>

        {/* 6 Radiating Ecosystem Plugin Cards (5 Built-in + 1 Co-Creator Slot) */}
        <div
          className={`mt-7 grid w-full gap-4 ${
            isPortrait
              ? "max-w-[940px] grid-cols-2"
              : "max-w-[1440px] grid-cols-3"
          }`}
        >
          {ECOSYSTEM_CARDS.map((card, idx) => {
            const p = easeOutBack(
              prog(t, 34.68 + idx * 0.14, 35.38 + idx * 0.14),
              1.3
            );
            const Icon = card.Icon;
            return (
              <div
                key={card.title}
                className="lg-dark-glass rounded-[22px] p-5"
                style={{
                  opacity: Math.min(1, p * 1.4),
                  transform: `translate3d(0, ${(1 - p) * 28}px, 0) scale(${
                    0.92 + p * 0.08
                  })`,
                }}
              >
                <div className="flex items-center justify-between">
                  <div
                    className="flex h-11 w-11 items-center justify-center rounded-[13px]"
                    style={{
                      backgroundColor: `${card.accent}22`,
                      color: card.accent,
                    }}
                  >
                    <Icon className="h-5 w-5" />
                  </div>
                  <span className="rounded-full border border-white/10 bg-white/[0.05] px-3 py-0.5 font-mono text-[12.5px] text-white/65">
                    {card.tag}
                  </span>
                </div>
                <p className="mt-4 text-[21px] font-semibold text-white">
                  {card.title}
                </p>
                <p className="mt-1 text-[15px] text-white/60">{card.desc}</p>
              </div>
            );
          })}

          {/* 6th Card: Pulsing Co-Creator Invite */}
          {(() => {
            const p = easeOutBack(prog(t, 35.42, 36.15), 1.45);
            const pulse = 0.72 + Math.sin(t * 4.5) * 0.28;
            return (
              <div
                className="relative flex flex-col justify-between overflow-hidden rounded-[22px] border-2 border-dashed border-[#38bdf8]/65 bg-gradient-to-br from-[#007aff]/20 via-[#5856d6]/16 to-transparent p-5"
                style={{
                  opacity: Math.min(1, p * 1.4),
                  transform: `translate3d(0, ${(1 - p) * 28}px, 0) scale(${
                    0.92 + p * 0.08
                  })`,
                  boxShadow: `0 0 ${Math.round(38 * pulse)}px -8px rgba(56,189,248,0.55)`,
                }}
              >
                <div className="flex items-center justify-between">
                  <div className="flex h-11 w-11 items-center justify-center rounded-[13px] bg-[#007aff] text-white shadow-[0_8px_20px_rgba(0,122,255,0.5)]">
                    <Plus className="h-6 w-6" />
                  </div>
                  <span className="inline-flex items-center gap-1.5 rounded-full bg-[#38bdf8]/20 px-3 py-1 font-mono text-[12.5px] font-semibold text-[#7dd3fc]">
                    <GitPullRequest className="h-3.5 w-3.5" />
                    PR Welcome
                  </span>
                </div>
                <div className="mt-4">
                  <p className="text-[21px] font-semibold text-white">
                    你的创意插件
                  </p>
                  <p className="mt-1 text-[15px] text-[#bae6fd]/85">
                    提 PR 合入生态 · 与万名创作者共享
                  </p>
                </div>
              </div>
            );
          })()}
        </div>

        {/* Bottom Cross-Platform Engineering Trust Strip */}
        <div
          className="mt-8 flex flex-wrap items-center justify-center gap-4 text-[16px] font-medium text-white/75"
          style={{
            opacity: trustP,
            transform: `translate3d(0, ${(1 - trustP) * 16}px, 0)`,
          }}
        >
          {[
            "macOS Apple Silicon",
            "Windows x64",
            "Rust + Tauri v2 + React 19",
            "双源自动在线更新",
          ].map((item) => (
            <span
              key={item}
              className="inline-flex items-center gap-2 rounded-full border border-white/12 bg-white/[0.05] px-4 py-2"
            >
              <Code2 className="h-4 w-4 text-[#38bdf8]" />
              {item}
            </span>
          ))}
        </div>
      </div>
    </div>
  );
}
