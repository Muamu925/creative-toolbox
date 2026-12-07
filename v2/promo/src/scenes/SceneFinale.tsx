import { ArrowUpRight, CheckCircle2, Sparkles, Star } from "lucide-react";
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

export function SceneFinale({ t, aspect }: SceneProps) {
  const env = sceneEnvelope(t, 39.2, 45.0, 0.55, 0.0);
  if (env <= 0.001) return null;

  const isPortrait = aspect === "9:16";

  const iconP = springOut(prog(t, 39.35, 40.35));
  const titleP = easeOutCubic(prog(t, 40.05, 40.95));
  const ctaP = easeOutBack(prog(t, 40.75, 41.6), 1.35);
  const pillsP = easeOutCubic(prog(t, 41.3, 42.1));

  // Gentle orbital glass ring & specular sheen during peaceful 2.5s final hold
  const orbitDeg = (t - 39.2) * 14;
  const shimmerX = ((t - 40.8) % 2.8) / 2.8;

  return (
    <div
      className="absolute inset-0 overflow-hidden"
      style={{
        opacity: env,
        background:
          "radial-gradient(880px 640px at 50% 42%, rgba(0,122,255,0.13), transparent 72%), radial-gradient(640px 520px at 24% 78%, rgba(88,86,214,0.09), transparent 70%), radial-gradient(640px 520px at 78% 22%, rgba(48,176,199,0.1), transparent 70%), #fbfbfd",
      }}
    >
      {/* Soft Expanding Specular Orbital Rings */}
      <div className="pointer-events-none absolute inset-0 flex items-center justify-center">
        <div
          className="rounded-full border border-[#007aff]/15"
          style={{
            width: isPortrait ? 640 : 760,
            height: isPortrait ? 640 : 760,
            transform: `scale(${0.84 + iconP * 0.16}) rotate(${orbitDeg}deg)`,
            boxShadow: "inset 0 0 80px rgba(0,122,255,0.05)",
          }}
        >
          <div className="h-3.5 w-3.5 translate-x-[120px] translate-y-[40px] rounded-full bg-[#007aff]/60 blur-[1px]" />
        </div>
        <div
          className="absolute rounded-full border border-black/[0.045]"
          style={{
            width: isPortrait ? 900 : 1080,
            height: isPortrait ? 900 : 1080,
            transform: `scale(${0.88 + iconP * 0.12}) rotate(${-orbitDeg * 0.6}deg)`,
          }}
        />
      </div>

      {/* Main Centered Gallery Finale Lockup */}
      <div className="relative z-10 flex h-full w-full flex-col items-center justify-center px-12 text-center">
        {/* Specular Liquid Glass Squircle framing the Real App Icon */}
        <div
          className="lg-window relative flex items-center justify-center rounded-[44px] p-5"
          style={{
            width: isPortrait ? 210 : 220,
            height: isPortrait ? 210 : 220,
            opacity: Math.min(1, iconP * 1.4),
            transform: `scale(${0.72 + iconP * 0.28})`,
            boxShadow:
              "inset 0 2px 0 rgba(255,255,255,0.98), 0 38px 90px -18px rgba(0,122,255,0.28), 0 14px 36px -10px rgba(15,23,42,0.14)",
          }}
        >
          <img
            src="/app-icon.png"
            alt="创作工具箱 v2"
            className="h-full w-full rounded-[32px] object-cover shadow-md"
          />
        </div>

        {/* Brand Title Lockup */}
        <div
          className="mt-9"
          style={{
            opacity: titleP,
            transform: `translate3d(0, ${(1 - titleP) * 26}px, 0)`,
          }}
        >
          <h1
            className={`font-semibold tracking-[-0.035em] text-[#1d1d1f] ${
              isPortrait ? "text-[74px] leading-[1.08]" : "text-[82px] leading-[1.05]"
            }`}
          >
            创作工具箱 <span className="text-[#007aff]">v2</span>
          </h1>
          <p
            className={`mt-3 font-medium tracking-tight text-[#636366] ${
              isPortrait ? "text-[29px]" : "text-[31px]"
            }`}
          >
            开源免费的跨平台设计师效率工作台
          </p>
        </div>

        {/* Primary GitHub Open-Source CTA Pill with Subtle Specular Sweep */}
        <div
          className="relative mt-10 overflow-hidden rounded-full bg-[#1d1d1f] px-8 py-4.5 text-white shadow-[0_26px_60px_-14px_rgba(15,23,42,0.45)]"
          style={{
            opacity: Math.min(1, ctaP * 1.4),
            transform: `translate3d(0, ${(1 - ctaP) * 22}px, 0) scale(${
              0.92 + ctaP * 0.08
            })`,
          }}
        >
          {/* Specular sheen */}
          {t > 41.0 && (
            <div
              className="pointer-events-none absolute top-0 bottom-0 w-36 -skew-x-24 bg-gradient-to-r from-transparent via-white/25 to-transparent"
              style={{ left: `${shimmerX * 140 - 20}%` }}
            />
          )}
          <div className="relative flex flex-wrap items-center justify-center gap-3.5">
            <span className="inline-flex items-center gap-1.5 rounded-full bg-white/14 px-3.5 py-1 text-[16px] font-semibold text-[#ffd60a]">
              <Star className="h-4 w-4 fill-[#ffd60a]" />
              Star &amp; Co-Create
            </span>
            <span
              className={`font-mono font-semibold tracking-tight ${
                isPortrait ? "text-[22px]" : "text-[25px]"
              }`}
            >
              github.com/Muamu925/creative-toolbox
            </span>
            <ArrowUpRight className="h-6 w-6 text-white/75" />
          </div>
        </div>

        {/* Clean 3-Pill Value Summary */}
        <div
          className="mt-9 flex flex-wrap items-center justify-center gap-4"
          style={{
            opacity: pillsP,
            transform: `translate3d(0, ${(1 - pillsP) * 16}px, 0)`,
          }}
        >
          {[
            { label: "MIT 永久开源免费", icon: Sparkles, color: "#007aff" },
            { label: "macOS & Windows 双端原生", icon: CheckCircle2, color: "#248a3d" },
            { label: "离线优先 · 双源自动更新", icon: CheckCircle2, color: "#5856d6" },
          ].map((pill) => {
            const Icon = pill.icon;
            return (
              <span
                key={pill.label}
                className="lg-pill-light inline-flex items-center gap-2 rounded-full px-5 py-2.5 text-[18px] font-semibold text-[#1d1d1f]"
              >
                <Icon className="h-5 w-5" style={{ color: pill.color }} />
                {pill.label}
              </span>
            );
          })}
        </div>
      </div>
    </div>
  );
}
